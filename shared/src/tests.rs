use std::collections::VecDeque;

use crux_core::{App as _, Command};
use crux_http::protocol::{HttpResponse, HttpResult};
use crux_kv::{KeyValueOperation, KeyValueResponse, KeyValueResult, value::Value};
use serde_json::{Value as Json, json};

use crate::{
    DRAFTS_KEY, EXPLORE_CACHE_KEY, EXPLORE_MODE_KEY, Effect, Event, GRID_SIZE_KEY, INAT_KEY, Model,
    Observing, SENT_KEY, ViewModel, YOURS_KEY,
    capabilities::{DelayResult, FileOperation, FileResult, Fix, LocationResult},
    model::{
        Bbox, DraftStatus, ExploreMode, Filters, GridSize, NewPhoto, Photo, RemoteImage, TaxonPick,
    },
    names::NamePart,
};

mod identifications;
mod visual_id;

/// Runs the app the way a shell would: collects the effects each update asks
/// for and feeds resolved effects' events back in.
#[derive(Default)]
struct Shell {
    app: Observing,
    model: Model,
    commands: Vec<Command<Effect, Event>>,
    effects: VecDeque<Effect>,
}

impl Shell {
    fn send(&mut self, event: Event) {
        let command = self.app.update(event, &mut self.model);
        self.commands.push(command);
        self.settle();
    }

    fn settle(&mut self) {
        loop {
            let mut events = vec![];
            for command in &mut self.commands {
                self.effects.extend(command.effects());
                events.extend(command.events());
            }
            if events.is_empty() {
                break;
            }
            for event in events {
                let command = self.app.update(event, &mut self.model);
                self.commands.push(command);
            }
        }
        self.effects.retain(|e| !matches!(e, Effect::Render(_)));
    }

    fn view(&self) -> ViewModel {
        self.app.view(&self.model)
    }

    /// Answer every pending key-value request: reads find nothing, writes
    /// succeed. Returns the writes as `(key, value)`.
    fn answer_storage(&mut self) -> Vec<(String, Json)> {
        let mut writes = vec![];
        let mut rest = VecDeque::new();
        while let Some(effect) = self.effects.pop_front() {
            let Effect::KeyValue(mut request) = effect else {
                rest.push_back(effect);
                continue;
            };
            let response = match &request.operation {
                KeyValueOperation::Set { key, value } => {
                    writes.push((key.clone(), serde_json::from_slice(value).unwrap()));
                    KeyValueResponse::Set {
                        previous: Value::None,
                    }
                }
                _ => KeyValueResponse::Get { value: Value::None },
            };
            request.resolve(KeyValueResult::Ok { response }).unwrap();
        }
        self.effects = rest;
        self.settle();
        writes
    }

    /// Answer the stored value for `key`, leaving other effects pending.
    fn answer_read(&mut self, key: &str, stored: &Json) {
        let position = self
            .effects
            .iter()
            .position(|e| {
                matches!(e, Effect::KeyValue(r)
                    if matches!(&r.operation, KeyValueOperation::Get { key: k } if k == key))
            })
            .unwrap_or_else(|| panic!("no pending read of {key}"));
        let Some(Effect::KeyValue(mut request)) = self.effects.remove(position) else {
            unreachable!()
        };
        let value = Value::Bytes(serde_json::to_vec(stored).unwrap());
        request
            .resolve(KeyValueResult::Ok {
                response: KeyValueResponse::Get { value },
            })
            .unwrap();
        self.settle();
    }

    /// The URLs of pending HTTP requests.
    fn http_urls(&self) -> Vec<String> {
        self.effects
            .iter()
            .filter_map(|e| match e {
                Effect::Http(r) => Some(r.operation.url.clone()),
                _ => None,
            })
            .collect()
    }

    /// Answer the pending HTTP request whose URL contains `path`.
    fn answer_http(&mut self, path: &str, result: HttpResult) {
        let position = self
            .effects
            .iter()
            .position(|e| matches!(e, Effect::Http(r) if r.operation.url.contains(path)))
            .unwrap_or_else(|| panic!("no pending request for {path}: {:?}", self.http_urls()));
        let Some(Effect::Http(mut request)) = self.effects.remove(position) else {
            unreachable!()
        };
        request.resolve(result).unwrap();
        self.settle();
    }

    fn answer_json(&mut self, path: &str, body: Json) {
        self.answer_http(path, HttpResult::Ok(HttpResponse::ok().json(body).build()));
    }

    fn fail_http(&mut self, path: &str) {
        let error = crux_http::HttpError::Io("offline".into());
        self.answer_http(path, HttpResult::Err(error));
    }

    fn take_location_request(
        &mut self,
    ) -> crux_core::Request<crate::capabilities::LocationOperation> {
        let position = self
            .effects
            .iter()
            .position(|e| matches!(e, Effect::Location(_)))
            .expect("no pending location request");
        let Some(Effect::Location(request)) = self.effects.remove(position) else {
            unreachable!()
        };
        request
    }

    /// The pending upload, if any, as `(operation, request)`.
    fn take_upload(&mut self) -> Option<crux_core::Request<FileOperation>> {
        let position = self.effects.iter().position(
            |e| matches!(e, Effect::File(r) if matches!(r.operation, FileOperation::Submit { .. })),
        )?;
        let Some(Effect::File(request)) = self.effects.remove(position) else {
            unreachable!()
        };
        Some(request)
    }

    /// Let the pending wait, if any, run out.
    fn finish_delay(&mut self) -> bool {
        let Some(position) = self
            .effects
            .iter()
            .position(|e| matches!(e, Effect::Delay(_)))
        else {
            return false;
        };
        let Some(Effect::Delay(mut request)) = self.effects.remove(position) else {
            unreachable!()
        };
        request.resolve(DelayResult::Elapsed).unwrap();
        self.settle();
        true
    }

    fn deleted_files(&self) -> Vec<String> {
        self.effects
            .iter()
            .filter_map(|e| match e {
                Effect::File(r) => match &r.operation {
                    FileOperation::Delete { photo_paths } => Some(photo_paths.clone()),
                    FileOperation::Submit { .. } | FileOperation::SubmitPhoto { .. } => None,
                },
                _ => None,
            })
            .flatten()
            .collect()
    }
}

fn occurrence(uri: &str, name: &str, date: Option<&str>) -> Json {
    let mut value = json!({
        "uri": uri,
        "observer": {"did": "did:plc:me", "handle": "me.test"},
        "effectiveTaxonomy": {"scientificName": name, "vernacularName": "Coast Live Oak",
            "rank": "species", "kingdom": "Plantae", "taxonId": "https://www.gbif.org/species/1"},
        "location": {"latitude": 37.5, "longitude": -122.25, "uncertaintyMeters": 30},
        "occurrenceRemarks": "on the ridge",
        "eventRemarks": "foggy",
        "organismQuantity": "3",
        "organismQuantityType": "individuals",
        "externalRecords": [{"uri": "https://www.inaturalist.org/observations/1"}],
        "images": [{"url": "/media/blob/did:plc:me/bafyone"}],
        "createdAt": "2026-11-12T00:00:00Z",
    });
    if let Some(date) = date {
        value["eventDate"] = json!(date);
    }
    value
}

fn photo(path: &str) -> NewPhoto {
    NewPhoto {
        path: path.into(),
        latitude: None,
        longitude: None,
        accuracy_meters: None,
        taken_at: None,
    }
}

/// A photo on the device, at `path`.
fn local(path: &str) -> Photo {
    Photo::Local(path.into())
}

fn locals(paths: &[&str]) -> Vec<Photo> {
    paths.iter().copied().map(local).collect()
}

/// The photo the server has on [`occurrence`]s, as a draft shows it.
fn uploaded_photo() -> Photo {
    Photo::Remote(RemoteImage {
        cid: "bafyone".into(),
        url: "https://observ.ing/media/blob/did:plc:me/bafyone".into(),
    })
}

fn started(token: Option<&str>, online: bool) -> Shell {
    let mut shell = Shell::default();
    shell.send(Event::Started {
        token: token.map(Into::into),
        online,
        base_url: None,
        photos_url: Some("file:///photos/".into()),
    });
    shell
}

/// A shell that is signed in and online, with startup requests answered,
/// and no iNaturalist account linked.
fn signed_in() -> Shell {
    let mut shell = signed_in_unanswered_inat();
    answer_inat(&mut shell, None, Json::Null);
    shell.answer_storage();
    shell
}

/// As [`signed_in`], with an iNaturalist account linked and these
/// preferences.
fn signed_in_linked(preferences: Json) -> Shell {
    let mut shell = signed_in_unanswered_inat();
    answer_inat(&mut shell, Some("me_on_inat"), preferences);
    shell.answer_storage();
    shell
}

/// A shell launched offline, signed in, that knew from an earlier launch
/// that no iNaturalist account was linked.
fn started_offline_unlinked() -> Shell {
    let mut shell = started(Some("tok"), false);
    shell.answer_read(INAT_KEY, &json!("Unlinked"));
    shell.answer_storage();
    shell
}

fn signed_in_unanswered_inat() -> Shell {
    let mut shell = started(Some("tok"), true);
    shell.answer_storage();
    shell.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    shell.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    shell.answer_storage();
    shell
}

fn new_located_draft(shell: &mut Shell, id: &str) {
    shell.send(Event::NewDraft {
        id: id.into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![NewPhoto {
            latitude: Some(37.8),
            longitude: Some(-122.2),
            taken_at: Some("2026-11-01T09:00:00-08:00".into()),
            ..photo(&format!("{id}.jpg"))
        }],
        use_device_location: false,
    });
    shell.answer_storage();
}

#[test]
fn startup_checks_the_session_and_loads_explore() {
    let mut shell = started(Some("tok"), true);
    let urls = shell.http_urls();
    assert!(urls.contains(&"https://observ.ing/oauth/me".to_string()));
    assert!(
        urls.iter()
            .any(|u| u.contains("/api/feeds/explore?limit=30"))
    );

    let Some(Effect::Http(me)) = shell
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Http(r) if r.operation.url.ends_with("/oauth/me")))
    else {
        panic!()
    };
    let auth = me
        .operation
        .headers
        .iter()
        .find(|h| h.name == "authorization");
    assert_eq!(auth.map(|h| h.value.as_str()), Some("Bearer tok"));

    shell.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    assert_eq!(shell.view().user.unwrap().handle, "me.test");
    assert!(shell.view().signed_in);
}

#[test]
fn an_expired_session_signs_out() {
    let mut shell = started(Some("tok"), true);
    shell.answer_json("/oauth/me", json!({"user": null}));
    assert!(!shell.view().signed_in);
    assert_eq!(shell.model.token, None);
}

#[test]
fn a_camera_draft_takes_the_device_location_and_current_time() {
    let mut shell = started(None, false);
    shell.answer_storage();
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![photo("a.jpg")],
        use_device_location: true,
    });
    let mut request = shell.take_location_request();
    request
        .resolve(LocationResult::Fix(Fix {
            latitude: 37.8,
            longitude: -122.2,
            accuracy_meters: Some(12),
        }))
        .unwrap();
    shell.settle();

    let draft = &shell.view().drafts[0];
    assert_eq!(draft.photos, locals(&["a.jpg"]));
    assert_eq!(draft.latitude, Some(37.8));
    assert_eq!(draft.longitude, Some(-122.2));
    assert_eq!(draft.uncertainty_meters, Some(12));
    assert_eq!(
        draft.event_date.as_deref(),
        Some("2026-11-12T10:00:00-08:00")
    );
    assert_eq!(draft.status, DraftStatus::Editing);
    assert!(draft.can_submit);
}

#[test]
fn an_imported_draft_takes_location_and_time_from_the_photos() {
    let mut shell = started(None, false);
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![
            photo("a.jpg"),
            NewPhoto {
                latitude: Some(36.0),
                longitude: Some(-121.0),
                accuracy_meters: Some(25),
                taken_at: Some("2026-10-01T08:30:00-07:00".into()),
                ..photo("b.jpg")
            },
        ],
        use_device_location: true,
    });
    assert!(
        !shell
            .effects
            .iter()
            .any(|e| matches!(e, Effect::Location(_)))
    );
    let draft = &shell.view().drafts[0];
    assert_eq!(
        (draft.latitude, draft.longitude),
        (Some(36.0), Some(-121.0))
    );
    assert_eq!(draft.uncertainty_meters, Some(25));
    assert_eq!(
        draft.event_date.as_deref(),
        Some("2026-10-01T08:30:00-07:00")
    );
}

#[test]
fn drafts_are_saved_on_every_change_and_restored_at_launch() {
    let mut shell = started(None, false);
    shell.answer_storage();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "under the oak".into(),
    });
    let writes = shell.answer_storage();
    let (key, saved) = writes.last().unwrap();
    assert_eq!(key, DRAFTS_KEY);
    assert_eq!(saved[0]["remarks"], "under the oak");

    let mut relaunched = started(None, false);
    relaunched.answer_read(DRAFTS_KEY, saved);
    let draft = &relaunched.view().drafts[0];
    assert_eq!(draft.remarks, "under the oak");
    assert_eq!(draft.photos, locals(&["d1.jpg"]));
}

#[test]
fn a_draft_without_coordinates_cannot_be_queued() {
    let mut shell = started(None, false);
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![photo("a.jpg")],
        use_device_location: false,
    });
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let draft = &shell.view().drafts[0];
    assert!(!draft.can_submit);
    assert_eq!(draft.status, DraftStatus::Editing);
}

#[test]
fn a_draft_submitted_offline_waits_then_uploads_when_back_online() {
    let mut shell = started_offline_unlinked();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: " under the oak ".into(),
    });
    shell.send(Event::SetTaxon {
        id: "d1".into(),
        taxon: Some(TaxonPick {
            scientific_name: "Quercus agrifolia".into(),
            common_name: None,
            rank: "species".into(),
            kingdom: Some("Plantae".into()),
            taxon_id: Some("https://www.gbif.org/species/1".into()),
            photo_url: None,
        }),
    });
    shell.send(Event::SubmitDraft { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].status, DraftStatus::Queued);
    assert!(shell.take_upload().is_none());

    shell.send(Event::ConnectivityChanged { online: true });
    let mut upload = shell.take_upload().expect("upload starts when online");
    assert_eq!(shell.view().drafts[0].status, DraftStatus::Uploading);
    let FileOperation::Submit {
        method,
        url,
        token,
        json,
        photo_paths,
    } = upload.operation.clone()
    else {
        panic!()
    };
    assert_eq!(method, "POST");
    assert_eq!(url, "https://observ.ing/api/occurrences");
    assert_eq!(token, "tok");
    assert_eq!(photo_paths, vec!["d1.jpg"]);
    let mut body: Json = serde_json::from_str(&json).unwrap();
    let rkey = body.as_object_mut().unwrap().remove("rkey");
    assert!(rkey.is_some_and(|k| k.is_string()));
    assert_eq!(
        body,
        json!({
            "latitude": 37.8,
            "longitude": -122.2,
            "eventDate": "2026-11-01T09:00:00-08:00",
            "occurrenceRemarks": "under the oak",
            "scientificName": "Quercus agrifolia",
            "taxonRank": "species",
            "kingdom": "Plantae",
            "taxonId": "https://www.gbif.org/species/1",
        })
    );

    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://x","cid":"c"}"#.into(),
        })
        .unwrap();
    shell.settle();
    assert!(shell.view().drafts.is_empty());
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
    let writes = shell.answer_storage();
    assert_eq!(writes.last().unwrap(), &(DRAFTS_KEY.to_string(), json!([])));
}

#[test]
fn submitting_saved_drafts_queues_those_that_can_be_sent() {
    let mut shell = started_offline_unlinked();
    new_located_draft(&mut shell, "saved");
    shell.send(Event::NewDraft {
        id: "unlocated".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![photo("u.jpg")],
        use_device_location: false,
    });
    new_located_draft(&mut shell, "rejected");
    shell.send(Event::ConnectivityChanged { online: true });
    shell.send(Event::SubmitDraft {
        id: "rejected".into(),
    });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 400,
            body: r#"{"error":"Invalid latitude"}"#.into(),
        })
        .unwrap();
    shell.settle();
    shell.send(Event::ConnectivityChanged { online: false });

    shell.send(Event::SubmitSaved);
    let statuses: Vec<_> = shell
        .view()
        .drafts
        .iter()
        .map(|d| (d.id.clone(), d.status.clone()))
        .collect();
    assert_eq!(
        statuses,
        vec![
            ("saved".to_string(), DraftStatus::Queued),
            ("unlocated".to_string(), DraftStatus::Editing),
            (
                "rejected".to_string(),
                DraftStatus::Failed("Invalid latitude".into())
            ),
        ]
    );

    shell.send(Event::ConnectivityChanged { online: true });
    let upload = shell.take_upload().expect("the queued draft uploads");
    let FileOperation::Submit { photo_paths, .. } = &upload.operation else {
        panic!()
    };
    assert_eq!(photo_paths, &vec!["saved.jpg".to_string()]);
}

#[test]
fn queued_drafts_upload_one_at_a_time() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    new_located_draft(&mut shell, "d2");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    shell.send(Event::SubmitDraft { id: "d2".into() });

    let mut first = shell.take_upload().unwrap();
    assert!(shell.take_upload().is_none());
    first
        .resolve(FileResult::Response {
            status: 200,
            body: "{}".into(),
        })
        .unwrap();
    shell.settle();
    let second = shell.take_upload().expect("next draft uploads");
    let FileOperation::Submit { photo_paths, .. } = &second.operation else {
        panic!()
    };
    assert_eq!(photo_paths, &vec!["d2.jpg".to_string()]);
}

#[test]
fn a_dropped_connection_requeues_the_draft() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Failed {
            message: "timed out".into(),
        })
        .unwrap();
    shell.settle();
    assert_eq!(shell.view().drafts[0].status, DraftStatus::Queued);
    assert!(
        shell.take_upload().is_none(),
        "no retry loop while unreachable"
    );

    shell.send(Event::SyncNow);
    assert!(shell.take_upload().is_some());
}

/// Answer the iNaturalist account request that a sign-in makes, as linked
/// to `login` or not, and the preference request a linked account makes.
fn answer_inat(shell: &mut Shell, login: Option<&str>, preferences: Json) {
    shell.answer_json(
        "/api/inat/account",
        json!({"enabled": true, "login": login, "linkedAt": null}),
    );
    if login.is_some() {
        shell.answer_json("/api/user/preferences", preferences);
    }
}

fn crosspost_preference(on: Option<bool>, require_photos: Option<bool>) -> Json {
    json!({
        "defaultLicense": null,
        "basemap": null,
        "crosspostInaturalist": on,
        "crosspostInaturalistRequirePhotos": require_photos,
    })
}

/// The JSON body of a pending upload.
fn upload_body(upload: &crux_core::Request<FileOperation>) -> Json {
    let FileOperation::Submit { json, .. } = &upload.operation else {
        panic!("not an upload")
    };
    serde_json::from_str(json).unwrap()
}

/// A new draft with coordinates but no photo.
fn new_draft_without_photo(shell: &mut Shell, id: &str) {
    shell.send(Event::NewDraft {
        id: id.into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![],
        use_device_location: false,
    });
    shell.send(Event::SetLocation {
        id: id.into(),
        latitude: 37.8,
        longitude: -122.2,
        uncertainty_meters: None,
    });
    shell.answer_storage();
}

#[test]
fn a_linked_user_can_post_a_new_draft_to_inaturalist_which_starts_off() {
    let mut shell = signed_in_linked(crosspost_preference(None, None));
    new_located_draft(&mut shell, "d1");
    let draft = &shell.view().drafts[0];
    assert!(draft.offers_crosspost);
    assert!(!draft.crosspost);

    shell.send(Event::SetCrosspost {
        id: "d1".into(),
        on: true,
    });
    assert!(shell.view().drafts[0].crosspost);
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], true);
}

#[test]
fn posting_to_inaturalist_follows_the_preference_and_its_need_for_photos() {
    let mut shell = signed_in_linked(crosspost_preference(Some(true), None));
    new_located_draft(&mut shell, "pictured");
    new_draft_without_photo(&mut shell, "bare");
    let view = shell.view();
    assert!(view.drafts[0].crosspost);
    // Photos are needed unless the user said otherwise.
    assert!(!view.drafts[1].crosspost);

    let mut shell = signed_in_linked(crosspost_preference(Some(true), Some(false)));
    new_draft_without_photo(&mut shell, "bare");
    assert!(shell.view().drafts[0].crosspost);

    // Turned off by the user, it stays off.
    shell.send(Event::SetCrosspost {
        id: "bare".into(),
        on: false,
    });
    shell.send(Event::SubmitDraft { id: "bare".into() });
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], false);
}

#[test]
fn a_draft_without_a_choice_takes_the_preference_as_it_is_when_it_uploads() {
    let mut shell = signed_in_unanswered_inat();
    new_draft_without_photo(&mut shell, "bare");
    shell.send(Event::SubmitDraft { id: "bare".into() });
    assert!(
        shell.take_upload().is_none(),
        "it waits to know whether to post it"
    );

    answer_inat(
        &mut shell,
        Some("me_on_inat"),
        crosspost_preference(Some(true), Some(false)),
    );
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], true);
}

#[test]
fn a_choice_made_before_the_account_is_known_again_is_kept() {
    let mut shell = signed_in_linked(crosspost_preference(None, None));
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetCrosspost {
        id: "d1".into(),
        on: true,
    });
    shell.send(Event::SaveDraft { id: "d1".into() });
    let writes = shell.answer_storage();
    let (_, saved) = writes.iter().rfind(|(key, _)| key == DRAFTS_KEY).unwrap();

    // Relaunched offline, queued, and online again before the account is
    // loaded.
    let mut relaunched = started(Some("tok"), false);
    relaunched.answer_read(DRAFTS_KEY, saved);
    relaunched.answer_storage();
    relaunched.send(Event::SubmitDraft { id: "d1".into() });
    relaunched.send(Event::ConnectivityChanged { online: true });
    let body = upload_body(&relaunched.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], true);
}

#[test]
fn the_account_is_remembered_for_an_offline_launch() {
    let mut shell = signed_in_unanswered_inat();
    answer_inat(
        &mut shell,
        Some("me_on_inat"),
        crosspost_preference(Some(true), Some(false)),
    );
    let writes = shell.answer_storage();
    let (_, stored) = writes.iter().rfind(|(key, _)| key == INAT_KEY).unwrap();

    let mut relaunched = started(Some("tok"), false);
    relaunched.answer_read(INAT_KEY, stored);
    relaunched.answer_storage();
    new_draft_without_photo(&mut relaunched, "bare");
    assert!(relaunched.view().drafts[0].offers_crosspost);
    assert!(relaunched.view().drafts[0].crosspost);
    relaunched.send(Event::SubmitDraft { id: "bare".into() });
    relaunched.send(Event::ConnectivityChanged { online: true });
    let body = upload_body(&relaunched.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], true);
}

#[test]
fn the_account_is_checked_again_and_a_failed_check_changes_nothing() {
    let mut shell = signed_in_linked(crosspost_preference(Some(true), Some(false)));
    new_draft_without_photo(&mut shell, "bare");

    // Pulling to refresh checks again, as linking or the preference may
    // have changed on the web.
    shell.send(Event::SyncNow);
    shell.fail_http("/api/inat/account");
    assert!(shell.view().drafts[0].crosspost);
    shell.send(Event::SyncNow);
    shell.answer_json(
        "/api/inat/account",
        json!({"enabled": true, "login": "me_on_inat"}),
    );
    shell.fail_http("/api/user/preferences");
    assert!(shell.view().drafts[0].crosspost);

    shell.send(Event::SyncNow);
    answer_inat(
        &mut shell,
        Some("me_on_inat"),
        crosspost_preference(Some(false), None),
    );
    assert!(!shell.view().drafts[0].crosspost);
    shell.send(Event::ConnectivityChanged { online: false });
    shell.send(Event::ConnectivityChanged { online: true });
    answer_inat(&mut shell, None, Json::Null);
    assert!(!shell.view().drafts[0].offers_crosspost);
}

#[test]
fn the_account_is_unknown_until_a_check_succeeds() {
    let mut shell = signed_in_unanswered_inat();
    shell.fail_http("/api/inat/account");
    new_draft_without_photo(&mut shell, "bare");
    assert!(!shell.view().drafts[0].offers_crosspost);
    shell.send(Event::SubmitDraft { id: "bare".into() });
    assert!(shell.take_upload().is_none());

    shell.send(Event::SyncNow);
    answer_inat(
        &mut shell,
        Some("me_on_inat"),
        crosspost_preference(Some(true), Some(false)),
    );
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body["crosspostToInaturalist"], true);
}

#[test]
fn an_answer_for_an_account_signed_out_of_is_dropped() {
    let mut shell = signed_in_unanswered_inat();
    shell.send(Event::SignedOut);
    shell.answer_json(
        "/api/inat/account",
        json!({"enabled": true, "login": "me_on_inat"}),
    );
    assert!(
        !shell
            .http_urls()
            .iter()
            .any(|u| u.contains("/api/user/preferences"))
    );
    new_located_draft(&mut shell, "d1");
    assert!(!shell.view().drafts[0].offers_crosspost);
}

#[test]
fn a_queued_draft_takes_the_default_of_the_account_that_uploads_it() {
    let mut shell = signed_in_linked(crosspost_preference(Some(true), Some(false)));
    shell.send(Event::ConnectivityChanged { online: false });
    new_draft_without_photo(&mut shell, "bare");
    shell.send(Event::SubmitDraft { id: "bare".into() });
    shell.send(Event::SignedOut);
    let writes = shell.answer_storage();
    let (_, stored) = writes.iter().rfind(|(key, _)| key == INAT_KEY).unwrap();
    assert_eq!(stored, &json!("Unknown"), "the account is forgotten");

    shell.send(Event::SignedIn {
        token: "tok2".into(),
    });
    shell.send(Event::ConnectivityChanged { online: true });
    shell.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:other", "handle": "other.test"}}),
    );
    assert!(shell.take_upload().is_none());
    answer_inat(&mut shell, None, Json::Null);
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body.get("crosspostToInaturalist"), None);
}

#[test]
fn without_a_linked_account_posting_to_inaturalist_is_not_offered() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    assert!(!shell.view().drafts[0].offers_crosspost);
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body.get("crosspostToInaturalist"), None);

    // A server that can't post to iNaturalist answers 404.
    let mut shell = signed_in_unanswered_inat();
    shell.answer_http(
        "/api/inat/account",
        HttpResult::Ok(HttpResponse::status(404).build()),
    );
    new_located_draft(&mut shell, "d1");
    assert!(!shell.view().drafts[0].offers_crosspost);
}

#[test]
fn an_edit_is_not_offered_posting_to_inaturalist() {
    let mut shell = signed_in_linked(crosspost_preference(Some(true), Some(false)));
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://me/occ/1", "Quercus agrifolia", None)]}),
    );
    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    assert!(!shell.view().drafts[0].offers_crosspost);
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let body = upload_body(&shell.take_upload().unwrap());
    assert_eq!(body.get("crosspostToInaturalist"), None);
}

#[test]
fn discarding_changes_puts_back_the_choice_to_post_to_inaturalist() {
    let mut shell = signed_in_linked(crosspost_preference(None, None));
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SaveDraft { id: "d1".into() });
    shell.send(Event::SetCrosspost {
        id: "d1".into(),
        on: true,
    });
    assert!(shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert!(!shell.view().drafts[0].crosspost);
}

#[test]
fn signing_out_forgets_the_inaturalist_account() {
    let mut shell = signed_in_linked(crosspost_preference(None, None));
    shell.send(Event::SignedOut);
    new_located_draft(&mut shell, "d1");
    assert!(!shell.view().drafts[0].offers_crosspost);
}

/// The microseconds since the epoch that a TID records.
fn tid_micros(tid: &str) -> u64 {
    const ALPHABET: &[u8] = b"234567abcdefghijklmnopqrstuvwxyz";
    let value = tid.bytes().fold(0u64, |value, c| {
        let digit = ALPHABET.iter().position(|&a| a == c).unwrap() as u64;
        (value << 5) | digit
    });
    value >> 10
}

#[test]
fn a_new_drafts_record_key_is_a_tid_from_when_it_was_made() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let body = upload_body(&shell.take_upload().unwrap());
    let rkey = body["rkey"]
        .as_str()
        .expect("a new draft sends its record key");
    assert_eq!(rkey.len(), 13);
    assert!(rkey.starts_with(|c| "234567abcdefghij".contains(c)));
    assert!(
        rkey.chars()
            .all(|c| "234567abcdefghijklmnopqrstuvwxyz".contains(c))
    );
    // 2026-11-12T10:00:00-08:00, the `now` the draft was made with.
    assert_eq!(tid_micros(rkey) / 1_000_000, 1_794_506_400);
}

#[test]
fn retrying_a_new_draft_sends_the_same_record_key() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    let rkey = upload_body(&upload)["rkey"].clone();
    assert!(rkey.is_string());
    // The server may have created the occurrence before the answer was lost.
    upload
        .resolve(FileResult::Failed {
            message: "timed out".into(),
        })
        .unwrap();
    shell.settle();
    shell.send(Event::SyncNow);
    let mut upload = shell.take_upload().unwrap();
    assert_eq!(upload_body(&upload)["rkey"], rkey);

    upload
        .resolve(FileResult::Response {
            status: 502,
            body: "Bad Gateway".into(),
        })
        .unwrap();
    shell.settle();
    let writes = shell.answer_storage();
    let (_, saved) = writes.iter().rfind(|(key, _)| key == DRAFTS_KEY).unwrap();
    let mut relaunched = started(Some("tok"), true);
    relaunched.answer_read(DRAFTS_KEY, saved);
    // Known to be unlinked, so the upload needn't wait for the account.
    relaunched.answer_read(INAT_KEY, &json!("Unlinked"));
    relaunched.send(Event::SubmitDraft { id: "d1".into() });
    let upload = relaunched.take_upload().unwrap();
    assert_eq!(upload_body(&upload)["rkey"], rkey);
}

#[test]
fn drafts_made_at_the_same_moment_get_different_record_keys() {
    let mut shell = signed_in();
    for (id, now) in [
        ("d1", "2026-11-12T10:00:00-08:00"),
        ("d2", "2026-11-12T18:00:00Z"),
    ] {
        shell.send(Event::NewDraft {
            id: id.into(),
            now: now.into(),
            photos: vec![NewPhoto {
                latitude: Some(37.8),
                longitude: Some(-122.2),
                ..photo(&format!("{id}.jpg"))
            }],
            use_device_location: false,
        });
        shell.answer_storage();
        shell.send(Event::SubmitDraft { id: id.into() });
    }
    let mut first = shell.take_upload().unwrap();
    let first_rkey = upload_body(&first)["rkey"].as_str().unwrap().to_string();
    first
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://x","cid":"c"}"#.into(),
        })
        .unwrap();
    shell.settle();
    let second = shell.take_upload().unwrap();
    let second_rkey = upload_body(&second)["rkey"].as_str().unwrap().to_string();
    assert_ne!(first_rkey, second_rkey);
    assert_eq!(tid_micros(&first_rkey) / 1_000_000, 1_794_506_400);
    assert_eq!(tid_micros(&second_rkey) / 1_000_000, 1_794_506_400);
}

#[test]
fn a_draft_saved_before_record_keys_uploads_without_one() {
    let mut shell = started(None, false);
    shell.answer_storage();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "under the oak".into(),
    });
    let writes = shell.answer_storage();
    let (_, saved) = writes.last().unwrap();
    let mut saved = saved.clone();
    saved[0].as_object_mut().unwrap().remove("rkey");

    let mut relaunched = started(Some("tok"), true);
    relaunched.answer_read(DRAFTS_KEY, &saved);
    // Known to be unlinked, so the upload needn't wait for the account.
    relaunched.answer_read(INAT_KEY, &json!("Unlinked"));
    relaunched.send(Event::SubmitDraft { id: "d1".into() });
    let body = upload_body(&relaunched.take_upload().unwrap());
    assert_eq!(body.get("rkey"), None);
}

#[test]
fn a_rejected_draft_is_kept_with_the_servers_reason() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 400,
            body: r#"{"error":"Invalid latitude"}"#.into(),
        })
        .unwrap();
    shell.settle();
    let draft = &shell.view().drafts[0];
    assert_eq!(draft.status, DraftStatus::Failed("Invalid latitude".into()));
    assert!(shell.deleted_files().is_empty());
}

#[test]
fn an_upload_refused_as_unauthorized_signs_out_and_keeps_the_draft_queued() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 401,
            body: "{}".into(),
        })
        .unwrap();
    shell.settle();
    assert!(!shell.view().signed_in);
    assert_eq!(shell.view().drafts[0].status, DraftStatus::Queued);
}

#[test]
fn a_draft_left_uploading_at_exit_is_queued_again_at_launch() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let writes = shell.answer_storage();
    let saved = &writes.last().unwrap().1;
    assert_eq!(saved[0]["status"], "Uploading");

    let mut relaunched = started(Some("tok"), false);
    relaunched.answer_read(DRAFTS_KEY, saved);
    assert_eq!(relaunched.view().drafts[0].status, DraftStatus::Queued);
}

#[test]
fn deleting_a_draft_deletes_its_photos() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::DeleteDraft { id: "d1".into() });
    assert!(shell.view().drafts.is_empty());
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
}

#[test]
fn editing_an_occurrence_sends_back_the_fields_this_app_does_not_edit() {
    let mut shell = signed_in();
    shell.send(Event::LoadMine);
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [occurrence("at://me/occ/1", "Quercus agrifolia", Some("2026-11-01"))]}),
    );
    assert!(shell.view().mine[0].is_mine);

    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    let draft = shell.view().drafts[0].clone();
    assert!(draft.is_edit);
    assert_eq!(draft.remarks, "on the ridge");
    assert_eq!(draft.photos, vec![uploaded_photo()]);

    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "moved".into(),
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let upload = shell.take_upload().unwrap();
    let FileOperation::Submit {
        method, url, json, ..
    } = &upload.operation
    else {
        panic!()
    };
    assert_eq!(method, "PUT");
    assert_eq!(url, "https://observ.ing/api/occurrences");
    let body: Json = serde_json::from_str(json).unwrap();
    assert_eq!(
        body,
        json!({
            "uri": "at://me/occ/1",
            "latitude": 37.5,
            "longitude": -122.25,
            "coordinateUncertaintyInMeters": 30,
            "eventDate": "2026-11-01",
            "occurrenceRemarks": "moved",
            "eventRemarks": "foggy",
            "organismQuantity": "3",
            "organismQuantityType": "individuals",
            "externalRecords": [{"uri": "https://www.inaturalist.org/observations/1"}],
            "photoOrder": [{"retained": "bafyone"}],
            "scientificName": "Quercus agrifolia",
            "taxonRank": "species",
            "kingdom": "Plantae",
            "taxonId": "https://www.gbif.org/species/1",
        })
    );
}

#[test]
fn explore_filters_are_sent_to_the_feed_and_pages_append() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        taxon: Some("Quercus agrifolia".into()),
        start_date: Some("2026-01-01".into()),
        ..Filters::default()
    }));
    assert!(shell.view().explore_loading);
    let url = shell.http_urls().pop().unwrap();
    assert_eq!(
        url,
        "https://observ.ing/api/feeds/explore?limit=30&taxon=Quercus%20agrifolia\
         &startDate=2026-01-01"
    );
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)],
            "cursor": "c|1"}),
    );
    let view = shell.view();
    assert!(!view.explore_loading);
    assert!(view.can_load_more);
    assert_eq!(view.explore[0].title, "Coast Live Oak");
    assert_eq!(
        view.explore[0].thumb_url.as_deref(),
        Some("https://observ.ing/media/thumb/did:plc:me/bafyone")
    );

    shell.send(Event::LoadMoreExplore);
    assert!(shell.http_urls().pop().unwrap().ends_with("&cursor=c%7C1"));
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/2", "Quercus agrifolia", None)]}),
    );
    let view = shell.view();
    assert_eq!(view.explore.len(), 2);
    assert!(!view.can_load_more);
}

#[test]
fn searching_a_map_area_applies_taxon_and_date_filters_on_the_device() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        taxon: Some("quercus".into()),
        start_date: Some("2026-06-01".into()),
        end_date: Some("2026-06-30".into()),
        ..Filters::default()
    }));
    shell.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    shell.send(Event::SearchArea(Some(Bbox {
        min_lat: 37.0,
        min_lng: -123.0,
        max_lat: 38.0,
        max_lng: -122.0,
    })));
    assert_eq!(
        shell.http_urls().pop().unwrap(),
        "https://observ.ing/api/occurrences/bbox?minLat=37&minLng=-123&maxLat=38&maxLng=-122\
         &limit=500"
    );
    shell.answer_json(
        "/api/occurrences/bbox",
        json!({"occurrences": [
            occurrence("at://a/in", "Quercus agrifolia", Some("2026-06-15T10:00:00Z")),
            occurrence("at://a/early", "Quercus agrifolia", Some("2026-05-31")),
            occurrence("at://a/undated", "Quercus agrifolia", None),
            occurrence("at://a/other", "Danaus plexippus", Some("2026-06-15")),
        ]}),
    );
    let view = shell.view();
    let uris: Vec<&str> = view.explore.iter().map(|o| o.uri.as_str()).collect();
    assert_eq!(uris, vec!["at://a/in"]);
    assert!(!view.can_load_more);
    assert!(view.area.is_some());
}

#[test]
fn yours_asks_the_feed_for_the_signed_in_users_occurrences() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        taxon: Some("quercus".into()),
        mine: true,
        ..Filters::default()
    }));
    assert_eq!(
        shell.http_urls().pop().unwrap(),
        "https://observ.ing/api/feeds/explore?limit=30&taxon=quercus&observer=did%3Aplc%3Ame"
    );
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)],
            "cursor": "c|1"}),
    );
    shell.send(Event::LoadMoreExplore);
    assert!(
        shell
            .http_urls()
            .pop()
            .unwrap()
            .ends_with("&observer=did%3Aplc%3Ame&cursor=c%7C1")
    );
}

#[test]
fn yours_keeps_only_the_signed_in_users_occurrences_in_a_map_area() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    shell.send(Event::SearchArea(Some(Bbox {
        min_lat: 37.0,
        min_lng: -123.0,
        max_lat: 38.0,
        max_lng: -122.0,
    })));
    let mut theirs = occurrence("at://b/1", "Quercus agrifolia", None);
    theirs["observer"] = json!({"did": "did:plc:someone", "handle": "someone.test"});
    shell.answer_json(
        "/api/occurrences/bbox",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None), theirs]}),
    );
    let uris: Vec<String> = shell.view().explore.into_iter().map(|o| o.uri).collect();
    assert_eq!(uris, vec!["at://a/1"]);
}

#[test]
fn an_observer_with_an_empty_display_name_is_shown_by_handle() {
    let mut shell = signed_in();
    let mut unnamed = occurrence("at://a/1", "Trifolium microdon", None);
    unnamed["observer"] = json!({"did": "did:plc:test", "handle": "test.bsky.social",
        "displayName": ""});
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", json!({"occurrences": [unnamed]}));
    assert_eq!(shell.view().explore[0].observer, "test.bsky.social");
}

#[test]
fn explore_occurrences_carry_what_grid_cards_show() {
    let mut shell = signed_in();
    let mut pictured = occurrence("at://a/1", "Quercus agrifolia", None);
    pictured["observer"]["avatar"] = json!("https://cdn.example/avatar.jpg");
    pictured["images"] = json!([
        {"url": "/media/blob/did:plc:me/one"},
        {"url": "/media/blob/did:plc:me/two"},
    ]);
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", json!({"occurrences": [pictured]}));
    let card = &shell.view().explore[0];
    assert_eq!(
        card.observer_avatar.as_deref(),
        Some("https://cdn.example/avatar.jpg")
    );
    assert_eq!(card.rank.as_deref(), Some("species"));
    assert_eq!(card.image_urls.len(), 2);
    assert_eq!(card.uncertainty_meters, Some(30));
}

fn italic(text: &str) -> NamePart {
    NamePart {
        text: text.into(),
        italic: true,
    }
}

fn upright(text: &str) -> NamePart {
    NamePart {
        text: text.into(),
        italic: false,
    }
}

#[test]
fn occurrence_names_come_in_the_styles_they_are_set_in() {
    let mut shell = signed_in();
    let common = occurrence("at://a/1", "Quercus agrifolia", None);
    let mut variety = occurrence("at://a/2", "Quercus agrifolia var. oxyadenia", None);
    variety["effectiveTaxonomy"]["vernacularName"] = Json::Null;
    variety["effectiveTaxonomy"]["rank"] = json!("variety");
    let mut unidentified = occurrence("at://a/3", "", None);
    unidentified
        .as_object_mut()
        .unwrap()
        .remove("effectiveTaxonomy");
    // Some genera go by their scientific name in English too.
    let mut same = occurrence("at://a/4", "Rhododendron", None);
    same["effectiveTaxonomy"]["vernacularName"] = json!("Rhododendron");
    same["effectiveTaxonomy"]["rank"] = json!("genus");
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [common, variety, unidentified, same]}),
    );
    let view = shell.view();

    assert_eq!(view.explore[0].title_parts, vec![upright("Coast Live Oak")]);
    assert_eq!(
        view.explore[0].scientific_name_parts,
        vec![italic("Quercus agrifolia")]
    );
    let variety_parts = vec![
        italic("Quercus agrifolia"),
        upright(" var. "),
        italic("oxyadenia"),
    ];
    assert_eq!(view.explore[1].title_parts, variety_parts);
    assert_eq!(view.explore[1].scientific_name_parts, variety_parts);
    assert_eq!(view.explore[2].title_parts, vec![upright("Unidentified")]);
    assert_eq!(view.explore[2].scientific_name_parts, vec![]);
    assert_eq!(view.explore[3].title_parts, vec![italic("Rhododendron")]);
}

#[test]
fn taxon_search_results_carry_their_names_styled_by_rank() {
    let mut shell = signed_in();
    shell.send(Event::SearchTaxa {
        query: "fag".into(),
    });
    shell.answer_json(
        "q=fag",
        json!({"results": [
            {"scientificName": "Fagaceae", "rank": "family"},
            {"scientificName": "Fagus", "rank": "genus"},
        ]}),
    );
    let parts: Vec<_> = shell
        .view()
        .taxon_results
        .iter()
        .map(|r| r.name_parts.clone())
        .collect();
    assert_eq!(
        parts,
        vec![vec![upright("Fagaceae")], vec![italic("Fagus")]]
    );
}

#[test]
fn a_drafts_taxon_carries_its_name_styled_by_rank() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    assert_eq!(shell.view().drafts[0].taxon_name_parts, vec![]);
    shell.send(Event::SetTaxon {
        id: "d1".into(),
        taxon: Some(live_oak()),
    });
    assert_eq!(
        shell.view().drafts[0].taxon_name_parts,
        vec![italic("Quercus agrifolia")]
    );
}

#[test]
fn the_grid_size_is_saved_and_restored_at_launch() {
    let mut shell = started(None, false);
    shell.answer_storage();
    assert_eq!(shell.view().grid_size, GridSize::Automatic);

    shell.send(Event::SetGridSize(GridSize::ExtraLarge));
    assert_eq!(shell.view().grid_size, GridSize::ExtraLarge);
    let writes = shell.answer_storage();
    let (key, saved) = writes.last().unwrap();
    assert_eq!(key, GRID_SIZE_KEY);

    let mut relaunched = started(None, false);
    relaunched.answer_read(GRID_SIZE_KEY, saved);
    assert_eq!(relaunched.view().grid_size, GridSize::ExtraLarge);
}

#[test]
fn the_explore_mode_is_saved_and_restored_at_launch() {
    let mut shell = started(None, false);
    shell.answer_storage();
    assert_eq!(shell.view().explore_mode, ExploreMode::Grid);

    shell.send(Event::SetExploreMode(ExploreMode::Map));
    assert_eq!(shell.view().explore_mode, ExploreMode::Map);
    let writes = shell.answer_storage();
    let (key, saved) = writes.last().unwrap();
    assert_eq!(key, EXPLORE_MODE_KEY);

    let mut relaunched = started(None, false);
    relaunched.answer_read(EXPLORE_MODE_KEY, saved);
    assert_eq!(relaunched.view().explore_mode, ExploreMode::Map);
}

#[test]
fn yours_is_saved_and_restored_at_launch() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    let writes = shell.answer_storage();
    let (_, saved) = writes.iter().find(|(key, _)| key == YOURS_KEY).unwrap();

    let mut relaunched = started(Some("tok"), true);
    relaunched.answer_read(YOURS_KEY, saved);
    assert!(relaunched.view().filters.mine);
    relaunched.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    assert!(
        relaunched
            .http_urls()
            .iter()
            .any(|u| u.contains("/api/feeds/explore") && u.contains("observer=did%3Aplc%3Ame")),
        "{:?}",
        relaunched.http_urls()
    );
}

#[test]
fn yours_restored_after_the_user_loads_reloads_explore() {
    let mut shell = started(Some("tok"), true);
    shell.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    shell.answer_read(YOURS_KEY, &json!(true));
    assert!(
        shell
            .http_urls()
            .iter()
            .any(|u| u.contains("/api/feeds/explore") && u.contains("observer=did%3Aplc%3Ame")),
        "{:?}",
        shell.http_urls()
    );
}

#[test]
fn signing_out_saves_yours_as_off() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_storage();
    shell.send(Event::SignedOut);
    let writes = shell.answer_storage();
    let (_, saved) = writes.iter().find(|(key, _)| key == YOURS_KEY).unwrap();
    assert_eq!(saved, &json!(false));
}

#[test]
fn yours_restored_offline_does_not_show_the_saved_results_for_everyone() {
    let cache = json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)]});

    let mut yours_first = started(Some("tok"), false);
    yours_first.answer_read(YOURS_KEY, &json!(true));
    yours_first.answer_read(EXPLORE_CACHE_KEY, &cache);
    assert!(yours_first.view().explore.is_empty());

    let mut cache_first = started(Some("tok"), false);
    cache_first.answer_read(EXPLORE_CACHE_KEY, &cache);
    cache_first.answer_read(YOURS_KEY, &json!(true));
    assert!(cache_first.view().explore.is_empty());
    assert!(!cache_first.view().explore_from_cache);
}

#[test]
fn yours_turned_on_before_the_user_loads_applies_once_they_do() {
    let mut shell = started(Some("tok"), true);
    shell.answer_storage();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    assert!(
        shell
            .http_urls()
            .iter()
            .any(|u| u.contains("/api/feeds/explore") && u.contains("observer=did%3Aplc%3Ame")),
        "{:?}",
        shell.http_urls()
    );
}

#[test]
fn an_upload_refreshes_explore_while_showing_yours() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://x","cid":"c"}"#.into(),
        })
        .unwrap();
    shell.settle();
    assert!(
        shell
            .http_urls()
            .iter()
            .any(|u| u.contains("/api/feeds/explore") && u.contains("observer=")),
        "{:?}",
        shell.http_urls()
    );
}

#[test]
fn results_limited_to_yours_are_not_saved_as_the_explore_cache() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)]}),
    );
    let writes = shell.answer_storage();
    assert!(writes.iter().all(|(key, _)| key != EXPLORE_CACHE_KEY));
}

#[test]
fn signing_out_turns_off_yours_and_reloads_explore() {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(Filters {
        mine: true,
        ..Filters::default()
    }));
    shell.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    shell.send(Event::SignedOut);
    assert!(!shell.view().filters.mine);
    assert!(
        shell
            .http_urls()
            .iter()
            .any(|u| u == "https://observ.ing/api/feeds/explore?limit=30")
    );
}

#[test]
fn offline_explore_shows_the_last_saved_results() {
    let mut online = signed_in();
    online.send(Event::RefreshExplore);
    online.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)]}),
    );
    let writes = online.answer_storage();
    let (key, cache) = writes.last().unwrap();
    assert_eq!(key, EXPLORE_CACHE_KEY);

    let mut offline = started(None, false);
    assert!(offline.http_urls().is_empty(), "no requests while offline");
    offline.answer_read(EXPLORE_CACHE_KEY, cache);
    let view = offline.view();
    assert_eq!(view.explore[0].uri, "at://a/1");
    assert!(view.explore_from_cache);
}

#[test]
fn a_failed_refresh_keeps_the_list_and_reports_the_error() {
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://a/1", "Quercus agrifolia", None)]}),
    );
    shell.send(Event::RefreshExplore);
    shell.fail_http("/api/feeds/explore");
    let view = shell.view();
    assert_eq!(view.explore.len(), 1);
    assert_eq!(
        view.explore_error.as_deref(),
        Some("Can't reach observ.ing.")
    );
    assert!(!view.explore_loading);
}

#[test]
fn taxon_search_ignores_short_queries_and_stale_answers() {
    let mut shell = signed_in();
    shell.send(Event::SearchTaxa { query: "q".into() });
    assert!(shell.http_urls().is_empty());

    shell.send(Event::SearchTaxa {
        query: "que".into(),
    });
    shell.send(Event::SearchTaxa {
        query: "quercus".into(),
    });
    let result = |name: &str| json!({"results": [{"scientificName": name, "rank": "genus"}]});
    shell.answer_json("q=quercus", result("Quercus"));
    shell.answer_json("q=que", result("Quelea"));
    assert_eq!(
        shell.view().taxon_results[0].taxon.scientific_name,
        "Quercus"
    );
}

#[test]
fn taxon_search_results_carry_photos() {
    let mut shell = signed_in();
    shell.send(Event::SearchTaxa {
        query: "quercus".into(),
    });
    shell.answer_json(
        "q=quercus",
        json!({"results": [
            {"scientificName": "Quercus", "rank": "genus", "photoUrl": "https://img/q.jpg"},
            {"scientificName": "Quercus agrifolia", "rank": "species", "photoUrl": null},
            // Wikidata's Commons links are http, which neither platform
            // will load; Commons serves them over https too.
            {
                "scientificName": "Quercus berberidifolia",
                "rank": "species",
                "photoUrl": "http://commons.wikimedia.org/wiki/Special:FilePath/Oak.JPG?width=100",
            },
        ]}),
    );
    let photos: Vec<_> = shell
        .view()
        .taxon_results
        .iter()
        .map(|r| r.taxon.photo_url.clone())
        .collect();
    assert_eq!(
        photos,
        vec![
            Some("https://img/q.jpg".into()),
            None,
            Some("https://commons.wikimedia.org/wiki/Special:FilePath/Oak.JPG?width=100".into()),
        ]
    );
}

#[test]
fn taxon_search_drops_repeated_results() {
    // Different taxa can share a scientific name; repeated records cannot be
    // told apart by the shells, which key their lists by the record.
    let mut shell = signed_in();
    shell.send(Event::SearchTaxa {
        query: "poly".into(),
    });
    shell.answer_json(
        "q=poly",
        json!({"results": [
            {"scientificName": "Polygonum aviculare", "rank": "species", "taxonId": "gbif:1"},
            {"scientificName": "Polygonum aviculare", "rank": "species", "taxonId": "gbif:2"},
            {"scientificName": "Polygonum aviculare", "rank": "species", "taxonId": "gbif:1"},
        ]}),
    );
    let ids: Vec<_> = shell
        .view()
        .taxon_results
        .iter()
        .map(|r| r.taxon.taxon_id.clone())
        .collect();
    assert_eq!(ids, vec![Some("gbif:1".into()), Some("gbif:2".into())]);
}

#[test]
fn signing_out_keeps_drafts() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SignedOut);
    assert!(!shell.view().signed_in);
    assert_eq!(shell.view().user, None);
    assert_eq!(shell.view().drafts.len(), 1);
}

#[test]
fn a_photo_is_kept_when_its_draft_is_uploading() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    assert!(shell.take_upload().is_some());
    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d1.jpg".into(),
    });
    assert_eq!(shell.view().drafts[0].photos, locals(&["d1.jpg"]));
    assert!(shell.deleted_files().is_empty());
}

#[test]
fn removing_a_photo_deletes_only_a_photo_of_that_draft() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    new_located_draft(&mut shell, "d2");
    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d2.jpg".into(),
    });
    assert!(shell.deleted_files().is_empty());
    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d1.jpg".into(),
    });
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
    assert!(shell.view().drafts[0].photos.is_empty());
}

/// A located draft "d1" with photos d1.jpg, b.jpg, and c.jpg, in that order.
fn draft_with_three_photos() -> Shell {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::AddPhotos {
        id: "d1".into(),
        photos: vec![photo("b.jpg"), photo("c.jpg")],
    });
    shell.answer_storage();
    shell
}

#[test]
fn moving_a_photo_puts_it_at_the_new_place_and_saves_the_draft() {
    let mut shell = draft_with_three_photos();
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("c.jpg"),
        to: 0,
    });
    assert_eq!(
        shell.view().drafts[0].photos,
        locals(&["c.jpg", "d1.jpg", "b.jpg"])
    );
    assert!(!shell.answer_storage().is_empty());
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("c.jpg"),
        to: 2,
    });
    assert_eq!(
        shell.view().drafts[0].photos,
        locals(&["d1.jpg", "b.jpg", "c.jpg"])
    );
}

#[test]
fn moving_a_photo_past_the_end_puts_it_last() {
    let mut shell = draft_with_three_photos();
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("d1.jpg"),
        to: 9,
    });
    assert_eq!(
        shell.view().drafts[0].photos,
        locals(&["b.jpg", "c.jpg", "d1.jpg"])
    );
}

#[test]
fn moving_a_photo_the_draft_does_not_have_changes_nothing() {
    let mut shell = draft_with_three_photos();
    let before = shell.view().drafts[0].clone();
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("other.jpg"),
        to: 0,
    });
    assert_eq!(shell.view().drafts[0], before);
    assert!(shell.answer_storage().is_empty());
}

#[test]
fn moving_a_photo_to_where_it_is_leaves_a_queued_draft_queued() {
    let mut shell = draft_with_three_photos();
    shell.send(Event::SubmitDraft { id: "d1".into() });
    shell.answer_storage();
    let before = shell.view().drafts[0].clone();
    assert_eq!(before.status, DraftStatus::Queued);
    for (path, to) in [("b.jpg", 1), ("c.jpg", 9)] {
        shell.send(Event::MovePhoto {
            id: "d1".into(),
            photo: local(path),
            to,
        });
        assert_eq!(shell.view().drafts[0], before);
        assert!(shell.answer_storage().is_empty());
    }
}

#[test]
fn a_photo_is_not_moved_while_its_draft_is_uploading() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::AddPhotos {
        id: "d1".into(),
        photos: vec![photo("b.jpg")],
    });
    shell.answer_storage();
    shell.send(Event::SubmitDraft { id: "d1".into() });
    assert!(shell.take_upload().is_some());
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("b.jpg"),
        to: 0,
    });
    assert_eq!(shell.view().drafts[0].photos, locals(&["d1.jpg", "b.jpg"]));
}

#[test]
fn photos_are_uploaded_in_the_order_they_were_moved_to() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::AddPhotos {
        id: "d1".into(),
        photos: vec![photo("b.jpg")],
    });
    shell.answer_storage();
    shell.send(Event::MovePhoto {
        id: "d1".into(),
        photo: local("b.jpg"),
        to: 0,
    });
    shell.answer_storage();
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let upload = shell.take_upload().expect("an upload");
    let FileOperation::Submit { photo_paths, .. } = &upload.operation else {
        panic!("not an upload: {:?}", upload.operation);
    };
    assert_eq!(
        photo_paths,
        &vec!["b.jpg".to_string(), "d1.jpg".to_string()]
    );
}

/// Editing the occurrence, whose one photo the server has, with new.jpg
/// added after it.
fn editing_with_a_new_photo() -> Shell {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.answer_storage();
    shell
}

#[test]
fn an_uploaded_photo_moves_among_the_new_ones() {
    let mut shell = editing_with_a_new_photo();
    shell.send(Event::MovePhoto {
        id: "e1".into(),
        photo: uploaded_photo(),
        to: 1,
    });
    assert_eq!(
        shell.view().drafts[0].photos,
        vec![local("new.jpg"), uploaded_photo()]
    );
    assert!(!shell.answer_storage().is_empty());
}

#[test]
fn an_edit_sends_the_order_of_its_photos() {
    let mut shell = editing_with_a_new_photo();
    shell.send(Event::MovePhoto {
        id: "e1".into(),
        photo: local("new.jpg"),
        to: 0,
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let upload = shell.take_upload().unwrap();
    let FileOperation::Submit {
        json, photo_paths, ..
    } = &upload.operation
    else {
        panic!("not an upload: {:?}", upload.operation);
    };
    // A new photo by its place among the photos sent.
    assert_eq!(photo_paths, &vec!["new.jpg".to_string()]);
    let body: Json = serde_json::from_str(json).unwrap();
    assert_eq!(
        body["photoOrder"],
        json!([{"new": 0}, {"retained": "bafyone"}])
    );
    // Which the order says too, and the server ignores alongside it.
    assert_eq!(body.get("retainedBlobCids"), None);
}

#[test]
fn an_edit_leaves_removed_photos_out_of_its_order() {
    let mut shell = editing_with_a_new_photo();
    shell.send(Event::RemoveRetainedImage {
        id: "e1".into(),
        cid: "bafyone".into(),
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let upload = shell.take_upload().unwrap();
    let FileOperation::Submit { json, .. } = &upload.operation else {
        panic!("not an upload: {:?}", upload.operation);
    };
    let body: Json = serde_json::from_str(json).unwrap();
    assert_eq!(body["photoOrder"], json!([{"new": 0}]));
}

#[test]
fn reordering_the_uploaded_photos_alone_is_a_change() {
    let mut two = occurrence("at://me/occ/1", "Quercus agrifolia", None);
    two["images"] = json!([
        {"url": "/media/blob/did:plc:me/bafyone"},
        {"url": "/media/blob/did:plc:me/bafytwo"},
    ]);
    let mut shell = editing(two, true);
    assert!(!shell.view().drafts[0].has_changes);
    let second = shell.view().drafts[0].photos[1].clone();
    shell.send(Event::MovePhoto {
        id: "e1".into(),
        photo: second,
        to: 0,
    });
    assert!(shell.view().drafts[0].has_changes);
    shell.send(Event::SaveDraft { id: "e1".into() });
    let shown = &shell.view().explore[0];
    assert!(shown.has_unsent_changes);
    assert_eq!(
        shown.image_urls,
        vec![
            "https://observ.ing/media/blob/did:plc:me/bafytwo",
            "https://observ.ing/media/blob/did:plc:me/bafyone",
        ]
    );
}

#[test]
fn a_saved_edit_shows_its_photos_in_their_new_order() {
    let mut shell = editing_with_a_new_photo();
    shell.send(Event::MovePhoto {
        id: "e1".into(),
        photo: local("new.jpg"),
        to: 0,
    });
    shell.send(Event::SaveDraft { id: "e1".into() });
    let shown = &shell.view().explore[0];
    assert_eq!(
        shown.image_urls,
        vec![
            "file:///photos/new.jpg",
            "https://observ.ing/media/blob/did:plc:me/bafyone",
        ]
    );
    assert_eq!(shown.thumb_url.as_deref(), Some("file:///photos/new.jpg"));
}

#[test]
fn drafts_stored_with_their_uploaded_photos_apart_keep_them_first() {
    // As drafts were stored before an edit could reorder the server's
    // photos.
    let fields = json!({
        "photos": ["new.jpg"],
        "retained_images": [{"cid": "bafyone", "url": "/media/blob/did:plc:me/bafyone"}],
        "latitude": 37.5,
        "longitude": -122.25,
        "remarks": "",
        "status": "Queued",
    });
    let mut draft = fields.clone();
    draft["id"] = json!("e1");
    draft["remote_uri"] = json!("at://me/occ/1");
    draft["saved"] = fields;
    let mut shell = started(None, false);
    shell.answer_read(DRAFTS_KEY, &json!([draft]));
    let draft = &shell.view().drafts[0];
    assert_eq!(
        draft.photos,
        vec![
            Photo::Remote(RemoteImage {
                cid: "bafyone".into(),
                url: "https://observ.ing/media/blob/did:plc:me/bafyone".into(),
            }),
            local("new.jpg"),
        ]
    );
    assert_eq!(draft.status, DraftStatus::Queued);
    // Its save came through the same way.
    assert!(!draft.has_unsaved_changes);
}

#[test]
fn photos_added_to_a_draft_that_cannot_take_them_are_deleted() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    assert!(shell.take_upload().is_some());
    shell.send(Event::AddPhotos {
        id: "d1".into(),
        photos: vec![photo("late.jpg")],
    });
    shell.send(Event::AddPhotos {
        id: "gone".into(),
        photos: vec![photo("orphan.jpg")],
    });
    assert_eq!(shell.view().drafts[0].photos, locals(&["d1.jpg"]));
    assert_eq!(shell.deleted_files(), vec!["late.jpg", "orphan.jpg"]);
}

#[test]
fn a_finished_upload_reloads_the_users_occurrences() {
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://me/occ/1", "Quercus agrifolia", None)]}),
    );
    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "moved".into(),
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://me/occ/1","cid":"c2"}"#.into(),
        })
        .unwrap();
    shell.settle();

    let mut updated = occurrence("at://me/occ/1", "Quercus agrifolia", None);
    updated["occurrenceRemarks"] = json!("moved");
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [updated]}),
    );
    let view = shell.view();
    assert_eq!(view.mine[0].remarks.as_deref(), Some("moved"));
    assert_eq!(view.explore[0].remarks.as_deref(), Some("moved"));
}

/// An occurrence of mine nobody has identified yet, at revision `cid`.
fn unidentified(uri: &str, cid: &str) -> Json {
    let mut value = occurrence(uri, "", None);
    value.as_object_mut().unwrap().remove("effectiveTaxonomy");
    value["cid"] = json!(cid);
    value
}

fn live_oak() -> TaxonPick {
    TaxonPick {
        scientific_name: "Quercus agrifolia".into(),
        common_name: Some("Coast Live Oak".into()),
        rank: "species".into(),
        kingdom: Some("Plantae".into()),
        taxon_id: Some("https://www.gbif.org/species/1".into()),
        photo_url: None,
    }
}

/// Signed in, with an unidentified occurrence in explore, edited to be a
/// coast live oak and sent. The server answers that it saved revision `c2`.
fn identified_by_edit() -> Shell {
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [unidentified("at://me/occ/1", "c1")]}),
    );
    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    shell.send(Event::SetTaxon {
        id: "e1".into(),
        taxon: Some(live_oak()),
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://me/occ/1","cid":"c2"}"#.into(),
        })
        .unwrap();
    shell.settle();
    shell
}

#[test]
fn a_sent_edit_shows_while_the_server_still_has_the_old_revision() {
    let mut shell = identified_by_edit();
    // The server takes a moment to index the edit, so the reload right after
    // still returns the old revision.
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [unidentified("at://me/occ/1", "c1")]}),
    );
    let view = shell.view();
    assert_eq!(view.mine[0].title, "Coast Live Oak");
    assert_eq!(view.explore[0].title, "Coast Live Oak");
    assert_eq!(view.explore[0].rank.as_deref(), Some("species"));

    shell.send(Event::EditOccurrence {
        id: "e2".into(),
        uri: "at://me/occ/1".into(),
    });
    assert_eq!(shell.view().drafts[0].taxon, Some(live_oak()));
}

#[test]
fn a_sent_edit_shows_until_its_identification_is_indexed() {
    let mut shell = identified_by_edit();
    // The new revision is indexed before the identification that follows it.
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [unidentified("at://me/occ/1", "c2")]}),
    );
    assert_eq!(shell.view().mine[0].title, "Coast Live Oak");
}

#[test]
fn a_sent_edit_saved_again_before_it_is_indexed_still_shows() {
    let mut shell = identified_by_edit();
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [unidentified("at://me/occ/1", "c1")]}),
    );
    shell.send(Event::EditOccurrence {
        id: "e2".into(),
        uri: "at://me/occ/1".into(),
    });
    shell.send(Event::SubmitDraft { id: "e2".into() });
    let mut upload = shell.take_upload().unwrap();
    // Nothing changed, so the server saved the same revision.
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://me/occ/1","cid":"c2"}"#.into(),
        })
        .unwrap();
    shell.settle();
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [unidentified("at://me/occ/1", "c1")]}),
    );
    assert_eq!(shell.view().mine[0].title, "Coast Live Oak");
}

#[test]
fn the_server_copy_replaces_a_sent_edit_once_indexed() {
    let mut shell = identified_by_edit();
    let mut indexed = occurrence("at://me/occ/1", "Quercus agrifolia", None);
    indexed["cid"] = json!("c2");
    indexed["effectiveTaxonomy"]["vernacularName"] = json!("California Live Oak");
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": [indexed]}),
    );
    let view = shell.view();
    assert_eq!(view.mine[0].title, "California Live Oak");
    assert_eq!(view.explore[0].title, "California Live Oak");
}

#[test]
fn a_draft_that_cannot_be_sent_fails_and_the_queue_moves_on() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    new_located_draft(&mut shell, "d2");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    shell.send(Event::SubmitDraft { id: "d2".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Unsendable {
            message: "A photo is missing from this device.".into(),
        })
        .unwrap();
    shell.settle();
    assert_eq!(
        shell.view().drafts[0].status,
        DraftStatus::Failed("A photo is missing from this device.".into())
    );
    let next = shell.take_upload().expect("the next draft uploads");
    let FileOperation::Submit { photo_paths, .. } = &next.operation else {
        panic!()
    };
    assert_eq!(photo_paths, &vec!["d2.jpg".to_string()]);
}

#[test]
fn editing_an_occurrence_again_resumes_its_unsent_edit() {
    let mut shell = started(Some("tok"), false);
    shell.answer_storage();
    shell.send(Event::ExploreCacheLoaded(Some(
        serde_json::to_vec(&json!({"occurrences": [
            occurrence("at://me/occ/1", "Quercus agrifolia", None)
        ]}))
        .unwrap(),
    )));
    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });

    shell.send(Event::EditOccurrence {
        id: "e2".into(),
        uri: "at://me/occ/1".into(),
    });
    let drafts = shell.view().drafts;
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].id, "e2");
    assert_eq!(drafts[0].photos, vec![uploaded_photo(), local("new.jpg")]);
    assert!(shell.deleted_files().is_empty());
}

fn resolve_location(shell: &mut Shell, latitude: f64, longitude: f64) {
    let mut request = shell.take_location_request();
    request
        .resolve(LocationResult::Fix(Fix {
            latitude,
            longitude,
            accuracy_meters: Some(12),
        }))
        .unwrap();
    shell.settle();
}

#[test]
fn a_late_device_location_keeps_a_location_set_by_hand() {
    let mut shell = started(None, false);
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![photo("a.jpg")],
        use_device_location: true,
    });
    shell.send(Event::SetLocation {
        id: "d1".into(),
        latitude: 36.0,
        longitude: -121.0,
        uncertainty_meters: None,
    });
    shell.send(Event::SubmitDraft { id: "d1".into() });
    resolve_location(&mut shell, 37.8, -122.2);
    let draft = &shell.view().drafts[0];
    assert_eq!(
        (draft.latitude, draft.longitude),
        (Some(36.0), Some(-121.0))
    );
    assert_eq!(draft.status, DraftStatus::Queued);
}

#[test]
fn a_device_location_asked_for_leaves_a_queued_draft_queued() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::UseDeviceLocation { id: "d1".into() });
    shell.send(Event::SubmitDraft { id: "d1".into() });
    resolve_location(&mut shell, 37.9, -122.3);
    let draft = &shell.view().drafts[0];
    assert_eq!(
        (draft.latitude, draft.longitude),
        (Some(37.9), Some(-122.3))
    );
    assert_eq!(draft.status, DraftStatus::Queued);
}

#[test]
fn a_repeated_connectivity_report_changes_nothing() {
    let mut shell = signed_in();
    shell.send(Event::ConnectivityChanged { online: true });
    assert!(shell.effects.is_empty(), "{:?}", shell.effects);
}

const DELETE_URL: &str = "https://observ.ing/api/occurrences/at%3A%2F%2Fme%2Focc%2F1";

/// Signed in (or not yet online), with one of the user's occurrences in
/// explore and in their own list, opened for editing as `e1`.
fn editing_an_occurrence(online: bool) -> Shell {
    editing(
        occurrence("at://me/occ/1", "Quercus agrifolia", None),
        online,
    )
}

/// Editing `occurrence`, as draft "e1", once it is in Explore and the
/// user's own list.
fn editing(occurrence: Json, online: bool) -> Shell {
    let mut shell = signed_in();
    let list = json!({"occurrences": [occurrence]});
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", list.clone());
    shell.send(Event::LoadMine);
    shell.answer_json("/api/profiles/did%3Aplc%3Ame/feed", list);
    shell.answer_storage();
    if !online {
        shell.send(Event::ConnectivityChanged { online: false });
    }
    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: "at://me/occ/1".into(),
    });
    shell.answer_storage();
    shell
}

fn deletion_status(shell: &Shell) -> DraftStatus {
    let draft = &shell.view().drafts[0];
    assert!(draft.deleting);
    draft.status.clone()
}

#[test]
fn deleting_an_occurrence_hides_it_and_sends_the_delete() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.send(Event::DeleteOccurrence { id: "e1".into() });

    let view = shell.view();
    assert!(view.explore.is_empty());
    assert!(view.mine.is_empty());
    assert_eq!(view.deleted, vec!["at://me/occ/1"]);
    assert_eq!(deletion_status(&shell), DraftStatus::Uploading);
    // The server's photo stays to show which occurrence it is.
    assert_eq!(shell.view().drafts[0].photos, vec![uploaded_photo()]);
    assert_eq!(shell.deleted_files(), vec!["new.jpg"]);
    let Some(Effect::Http(request)) = shell
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Http(r) if r.operation.url == DELETE_URL))
    else {
        panic!("no delete request: {:?}", shell.http_urls())
    };
    assert_eq!(request.operation.method, "DELETE");
    assert!(
        request
            .operation
            .headers
            .iter()
            .any(|h| h.name == "authorization" && h.value == "Bearer tok")
    );

    shell.answer_json(DELETE_URL, json!({"success": true}));
    assert!(shell.view().drafts.is_empty());
    let writes = shell.answer_storage();
    let cache = writes.iter().find(|(key, _)| key == EXPLORE_CACHE_KEY);
    assert_eq!(cache.unwrap().1["occurrences"], json!([]));
}

#[test]
fn a_deleted_occurrence_stays_hidden_until_the_server_drops_it() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.answer_json(DELETE_URL, json!({"success": true}));
    // The server drops it only once the delete reaches the firehose.
    let list = json!({"occurrences": [occurrence("at://me/occ/1", "Quercus agrifolia", None)]});
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", list.clone());
    shell.send(Event::LoadMine);
    shell.answer_json("/api/profiles/did%3Aplc%3Ame/feed", list);
    let view = shell.view();
    assert!(view.explore.is_empty());
    assert!(view.mine.is_empty());
}

#[test]
fn a_deletion_made_offline_waits_and_survives_a_relaunch() {
    let mut shell = editing_an_occurrence(false);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    assert_eq!(deletion_status(&shell), DraftStatus::Queued);
    assert!(shell.view().explore.is_empty());
    assert!(!shell.http_urls().contains(&DELETE_URL.to_string()));
    let writes = shell.answer_storage();
    let saved = &writes.iter().rfind(|(key, _)| key == DRAFTS_KEY).unwrap().1;

    let mut relaunched = started(Some("tok"), false);
    relaunched.answer_read(DRAFTS_KEY, saved);
    assert_eq!(deletion_status(&relaunched), DraftStatus::Queued);

    shell.send(Event::ConnectivityChanged { online: true });
    assert!(shell.http_urls().contains(&DELETE_URL.to_string()));
}

#[test]
fn a_deletion_the_server_refuses_keeps_its_reason_and_can_be_tried_again() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.answer_http(
        DELETE_URL,
        HttpResult::Ok(
            HttpResponse::status(403)
                .json(json!({"error": "Not your occurrence"}))
                .build(),
        ),
    );
    assert_eq!(
        deletion_status(&shell),
        DraftStatus::Failed("Not your occurrence".into())
    );
    assert!(
        shell.view().explore.is_empty(),
        "still hidden until given up"
    );

    shell.send(Event::SubmitDraft { id: "e1".into() });
    assert!(shell.http_urls().contains(&DELETE_URL.to_string()));
}

#[test]
fn a_deletion_without_an_answer_stays_queued() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.fail_http(DELETE_URL);
    assert_eq!(deletion_status(&shell), DraftStatus::Queued);
    assert!(!shell.http_urls().contains(&DELETE_URL.to_string()));

    shell.send(Event::SyncNow);
    assert!(shell.http_urls().contains(&DELETE_URL.to_string()));
}

#[test]
fn a_deletion_refused_as_unauthorized_signs_out_and_stays_queued() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.answer_http(
        DELETE_URL,
        HttpResult::Ok(HttpResponse::status(401).json(json!({})).build()),
    );
    assert!(!shell.view().signed_in);
    assert_eq!(deletion_status(&shell), DraftStatus::Queued);
}

#[test]
fn a_cancelled_deletion_shows_the_occurrence_again() {
    let mut shell = editing_an_occurrence(false);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.send(Event::DeleteDraft { id: "e1".into() });
    let view = shell.view();
    assert!(view.drafts.is_empty());
    assert!(view.deleted.is_empty());
    assert_eq!(view.explore.len(), 1);
    assert_eq!(view.mine.len(), 1);
}

#[test]
fn an_occurrence_being_deleted_cannot_be_edited() {
    let mut shell = editing_an_occurrence(false);
    shell.send(Event::DeleteOccurrence { id: "e1".into() });
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "moved".into(),
    });
    assert_eq!(shell.view().drafts[0].remarks, "on the ridge");
    assert_eq!(deletion_status(&shell), DraftStatus::Queued);

    shell.send(Event::EditOccurrence {
        id: "e2".into(),
        uri: "at://me/occ/1".into(),
    });
    let drafts = shell.view().drafts;
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].id, "e1");
}

#[test]
fn only_an_occurrence_on_the_server_can_be_deleted() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::DeleteOccurrence { id: "d1".into() });
    let draft = &shell.view().drafts[0];
    assert!(!draft.deleting);
    assert_eq!(draft.status, DraftStatus::Editing);
}

#[test]
fn an_edit_has_changes_only_while_it_differs_from_the_occurrence() {
    let mut shell = editing_an_occurrence(true);
    assert!(!shell.view().drafts[0].has_changes);

    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "moved".into(),
    });
    assert!(shell.view().drafts[0].has_changes);

    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "on the ridge".into(),
    });
    assert!(!shell.view().drafts[0].has_changes);

    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    assert!(shell.view().drafts[0].has_changes);
}

#[test]
fn a_new_draft_always_has_changes() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    assert!(shell.view().drafts[0].has_changes);
}

#[test]
fn discarding_an_edit_keeps_the_changes_saved_before() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "by the creek".into(),
    });
    shell.send(Event::SaveDraft { id: "e1".into() });
    let draft = &shell.view().drafts[0];
    assert!(draft.saved);
    assert!(!draft.has_unsaved_changes);

    shell.send(Event::SetEventDate {
        id: "e1".into(),
        date: Some("2026-11-01".into()),
    });
    assert!(shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "e1".into() });

    let draft = &shell.view().drafts[0];
    assert_eq!(draft.remarks, "by the creek");
    assert_eq!(draft.event_date, None);
    assert!(!draft.has_unsaved_changes);
    assert!(draft.has_changes);
}

#[test]
fn discarding_an_edit_never_saved_drops_it() {
    let mut shell = editing_an_occurrence(true);
    assert!(!shell.view().drafts[0].saved);
    assert!(!shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "by the creek".into(),
    });
    assert!(shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "e1".into() });
    assert!(shell.view().drafts.is_empty());
}

#[test]
fn discarding_a_new_draft_never_saved_deletes_it_and_its_photos() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    assert!(shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert!(shell.view().drafts.is_empty());
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
}

#[test]
fn a_photo_removed_after_a_save_is_kept_until_the_removal_is_saved() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SaveDraft { id: "d1".into() });
    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d1.jpg".into(),
    });
    assert!(shell.deleted_files().is_empty());
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].photos, locals(&["d1.jpg"]));
    assert!(shell.deleted_files().is_empty());

    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d1.jpg".into(),
    });
    shell.send(Event::SaveDraft { id: "d1".into() });
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
}

#[test]
fn discarding_deletes_photos_added_since_the_save() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SaveDraft { id: "d1".into() });
    shell.send(Event::AddPhotos {
        id: "d1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].photos, locals(&["d1.jpg"]));
    assert_eq!(shell.deleted_files(), vec!["new.jpg"]);
}

#[test]
fn deleting_a_draft_deletes_photos_removed_since_the_save() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SaveDraft { id: "d1".into() });
    shell.send(Event::RemovePhoto {
        id: "d1".into(),
        path: "d1.jpg".into(),
    });
    shell.send(Event::DeleteDraft { id: "d1".into() });
    assert_eq!(shell.deleted_files(), vec!["d1.jpg"]);
}

#[test]
fn discarding_changes_to_a_queued_draft_queues_it_again() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "under the oak".into(),
    });
    assert_eq!(shell.view().drafts[0].status, DraftStatus::Editing);
    shell.send(Event::DiscardChanges { id: "d1".into() });
    let draft = &shell.view().drafts[0];
    assert_eq!(draft.remarks, "");
    assert_eq!(draft.status, DraftStatus::Queued);
}

#[test]
fn discarding_changes_to_a_rejected_draft_keeps_the_servers_reason() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 400,
            body: r#"{"error":"bad date"}"#.into(),
        })
        .unwrap();
    shell.settle();
    let rejected = shell.view().drafts[0].status.clone();
    assert!(matches!(rejected, DraftStatus::Failed(_)));

    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "under the oak".into(),
    });
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].status, rejected);
}

#[test]
fn a_device_location_found_after_a_save_is_kept_by_discarding() {
    let mut shell = started(None, false);
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![photo("a.jpg")],
        use_device_location: true,
    });
    shell.send(Event::SaveDraft { id: "d1".into() });
    resolve_location(&mut shell, 37.8, -122.2);
    assert!(!shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].latitude, Some(37.8));
}

#[test]
fn a_device_location_asked_for_after_a_save_is_undone_by_discarding() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SaveDraft { id: "d1".into() });
    shell.send(Event::UseDeviceLocation { id: "d1".into() });
    resolve_location(&mut shell, 37.9, -122.3);
    assert!(shell.view().drafts[0].has_unsaved_changes);
    shell.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(shell.view().drafts[0].latitude, Some(37.8));
}

#[test]
fn a_draft_restored_at_launch_counts_as_saved() {
    let mut shell = started(None, false);
    shell.answer_storage();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "under the oak".into(),
    });
    let writes = shell.answer_storage();
    let (_, saved) = writes.last().unwrap();

    let mut relaunched = started(None, false);
    relaunched.answer_read(DRAFTS_KEY, saved);
    assert!(relaunched.view().drafts[0].saved);
    relaunched.send(Event::DiscardChanges { id: "d1".into() });
    assert_eq!(relaunched.view().drafts[0].remarks, "under the oak");
}

/// Signed in, with a new located draft uploaded and saved by the server as
/// `at://me/occ/new` at revision `c1`.
fn uploaded_new_draft(filters: Filters) -> Shell {
    let mut shell = signed_in();
    shell.send(Event::SetFilters(filters));
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://other/occ/1", "Quercus agrifolia", None)]}),
    );
    new_located_draft(&mut shell, "d1");
    shell.send(Event::SetRemarks {
        id: "d1".into(),
        remarks: "by the creek".into(),
    });
    shell.send(Event::SubmitDraft { id: "d1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://me/occ/new","cid":"c1"}"#.into(),
        })
        .unwrap();
    shell.settle();
    shell
}

#[test]
fn an_uploaded_occurrence_shows_at_the_top_before_the_server_indexes_it() {
    let mut shell = uploaded_new_draft(Filters::default());
    let view = shell.view();
    assert_eq!(view.explore[0].uri, "at://me/occ/new");
    assert_eq!(view.explore[0].remarks.as_deref(), Some("by the creek"));
    assert_eq!(view.explore[0].latitude, Some(37.8));
    assert!(view.explore[0].is_mine);
    assert_eq!(view.explore[0].observer, "me.test");
    assert_eq!(view.explore.len(), 2);

    // Reloads right after still come back without it.
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": []}),
    );
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://other/occ/1", "Quercus agrifolia", None)]}),
    );
    let view = shell.view();
    assert_eq!(view.explore[0].uri, "at://me/occ/new");
    assert_eq!(view.mine[0].uri, "at://me/occ/new");

    // Once indexed, the server's copy is shown, once.
    let mut indexed = occurrence("at://me/occ/new", "Quercus agrifolia", None);
    indexed["cid"] = json!("c1");
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [indexed, occurrence("at://other/occ/1", "Quercus agrifolia", None)]}),
    );
    let view = shell.view();
    assert_eq!(view.explore.len(), 2);
    assert_eq!(view.explore[0].title, "Coast Live Oak");
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://other/occ/1", "Quercus agrifolia", None)]}),
    );
    assert_eq!(shell.view().explore.len(), 1);
}

#[test]
fn an_uploaded_occurrence_stays_out_of_explore_filtered_against_it() {
    let shell = uploaded_new_draft(Filters {
        taxon: Some("Quercus".into()),
        ..Filters::default()
    });
    let view = shell.view();
    assert!(view.explore.iter().all(|o| o.uri != "at://me/occ/new"));
    assert_eq!(view.mine[0].uri, "at://me/occ/new");
}

#[test]
fn a_draft_shows_it_is_locating_until_the_device_answers() {
    let mut shell = started(None, false);
    new_located_draft(&mut shell, "d1");
    assert!(!shell.view().drafts[0].locating);
    shell.send(Event::UseDeviceLocation { id: "d1".into() });
    assert!(shell.view().drafts[0].locating);
    resolve_location(&mut shell, 37.9, -122.3);
    assert!(!shell.view().drafts[0].locating);

    // No fix ends it too.
    shell.send(Event::UseDeviceLocation { id: "d1".into() });
    let mut request = shell.take_location_request();
    request.resolve(LocationResult::Unavailable).unwrap();
    shell.settle();
    assert!(!shell.view().drafts[0].locating);
}

#[test]
fn a_new_draft_is_locating_while_it_waits_for_the_device() {
    let mut shell = started(None, false);
    shell.send(Event::NewDraft {
        id: "d1".into(),
        now: "2026-11-12T10:00:00-08:00".into(),
        photos: vec![],
        use_device_location: true,
    });
    assert!(shell.view().drafts[0].locating);
    resolve_location(&mut shell, 37.9, -122.3);
    assert!(!shell.view().drafts[0].locating);
}

#[test]
fn a_saved_edit_shows_in_the_lists_before_it_is_uploaded() {
    let mut shell = editing_an_occurrence(true);
    assert!(!shell.view().explore[0].has_unsent_changes);
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "by the creek".into(),
    });
    // Not until it is saved.
    let view = shell.view();
    assert_eq!(view.explore[0].remarks.as_deref(), Some("on the ridge"));
    assert!(!view.explore[0].has_unsent_changes);

    shell.send(Event::SaveDraft { id: "e1".into() });
    // Changes made since the save don't show.
    shell.send(Event::SetEventDate {
        id: "e1".into(),
        date: Some("2026-11-01".into()),
    });
    let view = shell.view();
    for shown in [&view.explore[0], &view.mine[0]] {
        assert_eq!(shown.remarks.as_deref(), Some("by the creek"));
        assert_eq!(shown.event_date, None);
        assert!(shown.has_unsent_changes);
    }
}

#[test]
fn a_saved_edit_that_changes_nothing_is_not_marked() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::SaveDraft { id: "e1".into() });
    assert!(!shell.view().explore[0].has_unsent_changes);
}

#[test]
fn a_saved_edit_adding_only_a_photo_is_marked() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.send(Event::SaveDraft { id: "e1".into() });
    let shown = &shell.view().explore[0];
    assert!(shown.has_unsent_changes);
    // The server's photo, then the one added, from the device.
    assert_eq!(shown.image_urls.len(), 2);
    assert_eq!(shown.image_urls[1], "file:///photos/new.jpg");
}

#[test]
fn a_queued_edit_shows_until_the_server_has_it() {
    let mut shell = editing_an_occurrence(false);
    shell.send(Event::SetRemarks {
        id: "e1".into(),
        remarks: "by the creek".into(),
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let shown = &shell.view().explore[0];
    assert_eq!(shown.remarks.as_deref(), Some("by the creek"));
    assert!(shown.has_unsent_changes);
}

const NEW: &str = "at://me/occ/new";

/// The user's own list, with the new upload indexed with a photo.
fn indexed_upload() -> Json {
    let mut indexed = occurrence(NEW, "Quercus agrifolia", None);
    indexed["cid"] = json!("c1");
    indexed["images"] = json!([{"url": "/media/blob/did:plc:me/bafyserver"}]);
    json!({"occurrences": [indexed]})
}

#[test]
fn an_uploaded_photo_shows_from_the_device_until_the_server_has_it() {
    let mut shell = uploaded_new_draft(Filters::default());
    let shown = &shell.view().explore[0];
    assert_eq!(shown.image_urls, vec!["file:///photos/d1.jpg"]);
    assert_eq!(shown.thumb_url.as_deref(), Some("file:///photos/d1.jpg"));
    assert!(!shell.deleted_files().contains(&"d1.jpg".to_string()));

    shell.answer_json("/api/profiles/did%3Aplc%3Ame/feed", indexed_upload());
    let shown = &shell.view().explore[0];
    assert_eq!(
        shown.image_urls,
        vec!["https://observ.ing/media/blob/did:plc:me/bafyserver"]
    );
    assert!(shell.deleted_files().contains(&"d1.jpg".to_string()));
}

#[test]
fn the_app_checks_again_for_an_upload_the_server_has_not_indexed() {
    let mut shell = uploaded_new_draft(Filters::default());
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": []}),
    );
    assert!(shell.http_urls().is_empty(), "{:?}", shell.http_urls());
    assert!(shell.finish_delay());
    shell.answer_json("/api/profiles/did%3Aplc%3Ame/feed", indexed_upload());
    assert!(shell.view().explore[0].image_urls[0].starts_with("https://"));
    // Nothing left to check, so the next wait ends with no request.
    shell.finish_delay();
    assert!(shell.http_urls().is_empty(), "{:?}", shell.http_urls());
    assert!(!shell.finish_delay());
}

#[test]
fn the_app_stops_checking_after_a_while() {
    let mut shell = uploaded_new_draft(Filters::default());
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": []}),
    );
    let mut checks = 0;
    while shell.finish_delay() {
        checks += 1;
        shell.answer_json(
            "/api/profiles/did%3Aplc%3Ame/feed",
            json!({"occurrences": []}),
        );
    }
    assert_eq!(checks, 4);
}

#[test]
fn an_upload_kept_out_of_reloads_ten_times_is_given_up() {
    let mut shell = uploaded_new_draft(Filters::default());
    for _ in 0..10 {
        assert_eq!(shell.view().mine.first().map(|o| o.uri.as_str()), Some(NEW));
        shell.answer_json(
            "/api/profiles/did%3Aplc%3Ame/feed",
            json!({"occurrences": []}),
        );
        shell.send(Event::LoadMine);
    }
    shell.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": []}),
    );
    assert!(shell.view().mine.is_empty());
    assert!(shell.deleted_files().contains(&"d1.jpg".to_string()));
}

#[test]
fn an_upload_not_yet_indexed_is_kept_across_a_launch() {
    let mut shell = uploaded_new_draft(Filters::default());
    let writes = shell.answer_storage();
    let (_, sent) = writes
        .iter()
        .rev()
        .find(|(key, _)| key == SENT_KEY)
        .expect("sent occurrences saved");

    let mut relaunched = started(Some("tok"), true);
    relaunched.answer_read(SENT_KEY, sent);
    relaunched.answer_storage();
    relaunched.answer_json(
        "/oauth/me",
        json!({"user": {"did": "did:plc:me", "handle": "me.test"}}),
    );
    relaunched.answer_json("/api/feeds/explore", json!({"occurrences": []}));
    relaunched.send(Event::LoadMine);
    relaunched.answer_json(
        "/api/profiles/did%3Aplc%3Ame/feed",
        json!({"occurrences": []}),
    );
    let view = relaunched.view();
    assert_eq!(view.mine[0].uri, NEW);
    assert_eq!(view.mine[0].image_urls, vec!["file:///photos/d1.jpg"]);
    assert_eq!(view.explore[0].uri, NEW);
}

#[test]
fn a_sent_edit_shows_its_new_photo_until_the_server_has_it() {
    let mut shell = editing_an_occurrence(true);
    shell.send(Event::AddPhotos {
        id: "e1".into(),
        photos: vec![photo("new.jpg")],
    });
    shell.send(Event::SubmitDraft { id: "e1".into() });
    let mut upload = shell.take_upload().unwrap();
    upload
        .resolve(FileResult::Response {
            status: 200,
            body: r#"{"success":true,"uri":"at://me/occ/1","cid":"c2"}"#.into(),
        })
        .unwrap();
    shell.settle();
    let shown = &shell.view().explore[0];
    assert_eq!(shown.image_urls.len(), 2);
    assert_eq!(shown.image_urls[1], "file:///photos/new.jpg");
    assert!(!shell.deleted_files().contains(&"new.jpg".to_string()));
}

#[test]
fn signing_out_deletes_the_photos_kept_for_sent_occurrences() {
    let mut shell = uploaded_new_draft(Filters::default());
    shell.send(Event::SignedOut);
    assert!(shell.deleted_files().contains(&"d1.jpg".to_string()));
}
