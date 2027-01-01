//! Loading an occurrence's identifications, and adding, confirming, and
//! withdrawing the user's own.

use super::*;
use crate::{IdentificationAction, IdentificationView, IdentificationsView};

const OCC: &str = "at://other/occ/1";
const DETAIL: &str = "/api/occurrences/at%3A%2F%2Fother%2Focc%2F1";
const ME: &str = "did:plc:me";

/// Someone else's occurrence, a coast live oak at revision `c1`.
fn oak() -> Json {
    let mut value = occurrence(OCC, "Quercus agrifolia", None);
    value["cid"] = json!("c1");
    value["observer"] = json!({"did": "did:plc:other", "handle": "other.test"});
    value
}

/// An identification by `did` as the server sends it.
fn identification(key: &str, did: &str, name: &str, date: &str) -> Json {
    json!({
        "uri": format!("at://{did}/id/{key}"),
        "cid": format!("cid-{key}"),
        "did": did,
        "subject_uri": OCC,
        "subject_cid": "c1",
        "scientific_name": name,
        "taxon_rank": "species",
        "kingdom": "Plantae",
        "taxon_id": "https://www.gbif.org/species/1",
        "date_identified": date,
        "identifier": {"did": did, "handle": format!("{}.test", did.trim_start_matches("did:plc:"))},
    })
}

fn by_observer() -> Json {
    identification(
        "first",
        "did:plc:other",
        "Quercus agrifolia",
        "2026-11-12T00:00:00Z",
    )
}

/// The detail of `occurrence`, with its identifications newest first, as the
/// server sends them.
fn detail(occurrence: &Json, identifications: &[Json]) -> Json {
    json!({"occurrence": occurrence, "identifications": identifications, "comments": []})
}

/// Signed in, with [`oak`] in explore and its identifications loaded.
fn viewing(identifications: &[Json]) -> Shell {
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", json!({"occurrences": [oak()]}));
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&oak(), identifications));
    shell.answer_storage();
    shell
}

fn shown(shell: &Shell) -> IdentificationsView {
    shell
        .view()
        .identifications
        .into_iter()
        .find(|d| d.uri == OCC)
        .expect("identifications asked for")
}

fn names(view: &IdentificationsView) -> Vec<&str> {
    view.identifications
        .iter()
        .map(|i| i.scientific_name.as_str())
        .collect()
}

/// The pending `method` request whose URL contains `path`, as its URL and
/// JSON body.
fn request(shell: &Shell, method: &str, path: &str) -> Option<(String, Json)> {
    shell.effects.iter().find_map(|e| match e {
        Effect::Http(r) if r.operation.method == method && r.operation.url.contains(path) => {
            Some((
                r.operation.url.clone(),
                serde_json::from_slice(&r.operation.body).unwrap_or(Json::Null),
            ))
        }
        _ => None,
    })
}

fn valley_oak() -> TaxonPick {
    TaxonPick {
        scientific_name: "Quercus lobata".into(),
        common_name: Some("Valley Oak".into()),
        taxon_id: Some("https://www.gbif.org/species/2".into()),
        ..live_oak()
    }
}

fn saved(key: &str) -> Json {
    json!({"success": true, "uri": format!("at://{ME}/id/{key}"), "cid": format!("cid-{key}")})
}

fn server_error(shell: &mut Shell, path: &str, status: u16, message: &str) {
    shell.answer_http(
        path,
        HttpResult::Ok(
            HttpResponse::status(status)
                .json(json!({"error": message}))
                .build(),
        ),
    );
}

#[test]
fn identifications_are_listed_oldest_first() {
    let mut shell = signed_in();
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    assert!(shown(&shell).loading);

    let mut theirs = identification(
        "second",
        "did:plc:third",
        "Quercus lobata",
        "2026-11-13T00:00:00Z",
    );
    theirs["identifier"]["displayName"] = json!("Third Person");
    theirs["identifier"]["avatar"] = json!("https://cdn.test/third.jpg");
    shell.answer_json(DETAIL, detail(&oak(), &[theirs, by_observer()]));

    let view = shown(&shell);
    assert!(!view.loading);
    assert_eq!(view.error, None);
    assert_eq!(names(&view), ["Quercus agrifolia", "Quercus lobata"]);
    assert_eq!(
        view.identifications[1],
        IdentificationView {
            uri: "at://did:plc:third/id/second".into(),
            identifier: "Third Person".into(),
            identifier_avatar: Some("https://cdn.test/third.jpg".into()),
            scientific_name: "Quercus lobata".into(),
            name_parts: vec![italic("Quercus lobata")],
            rank: Some("species".into()),
            date: Some("2026-11-13T00:00:00Z".into()),
            is_mine: false,
            is_observers: false,
            is_superseded: false,
            changed: None,
            can_confirm: false,
        }
    );
    assert!(view.identifications[0].is_observers);
    assert_eq!(view.identifications[0].identifier, "other.test");
}

#[test]
fn only_an_identifiers_latest_stands_and_only_the_observers_first_is_marked() {
    let shell = viewing(&[
        identification(
            "third",
            "did:plc:other",
            "Quercus lobata",
            "2026-11-14T00:00:00Z",
        ),
        identification("second", ME, "Quercus agrifolia", "2026-11-13T00:00:00Z"),
        by_observer(),
    ]);
    let ids = shown(&shell).identifications;
    let marks: Vec<_> = ids
        .iter()
        .map(|i| (i.is_superseded, i.is_observers, i.is_mine))
        .collect();
    assert_eq!(
        marks,
        [
            (true, true, false),
            (false, false, true),
            (false, false, false)
        ]
    );
}

#[test]
fn a_standing_identification_says_what_changed_since() {
    let changed = |fields: Json, did: &str| {
        let mut id = identification("x", did, "Quercus agrifolia", "2026-11-13T00:00:00Z");
        id["changedSinceId"] = fields;
        let view = shown(&viewing(&[id]));
        (
            view.identifications[0].changed.clone(),
            view.identifications[0].can_confirm,
        )
    };
    assert_eq!(
        changed(json!(["eventDate"]), ME),
        (Some("Date changed after this ID".into()), true)
    );
    assert_eq!(
        changed(json!(["eventDate", "location"]), "did:plc:other"),
        (
            Some("Date and location changed after this ID".into()),
            false
        )
    );
    assert_eq!(
        changed(json!(["photos", "location", "organismQuantity"]), ME).0,
        Some("Photos, location, and quantity changed after this ID".into())
    );
    assert_eq!(changed(json!([]), ME), (None, false));
    assert_eq!(changed(Json::Null, ME), (None, false));

    let mut old = identification("old", ME, "Quercus agrifolia", "2026-11-12T00:00:00Z");
    old["changedSinceId"] = json!(["eventDate"]);
    let new = identification("new", ME, "Quercus lobata", "2026-11-13T00:00:00Z");
    let view = shown(&viewing(&[new, old]));
    assert_eq!(view.identifications[0].changed, None);
    assert!(!view.identifications[0].can_confirm);
}

#[test]
fn a_failed_load_says_so_and_loads_again_when_back_online() {
    let mut shell = signed_in();
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.fail_http(DETAIL);
    let view = shown(&shell);
    assert!(!view.loading);
    assert_eq!(view.error.as_deref(), Some("Can't reach observ.ing."));

    shell.send(Event::ConnectivityChanged { online: false });
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    assert!(request(&shell, "GET", DETAIL).is_none());
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("Can't reach observ.ing.")
    );

    shell.send(Event::ConnectivityChanged { online: true });
    shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    let view = shown(&shell);
    assert_eq!(view.error, None);
    assert_eq!(names(&view), ["Quercus agrifolia"]);
}

#[test]
fn a_failed_reload_leaves_what_was_loaded() {
    let mut shell = viewing(&[by_observer()]);
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    assert!(!shown(&shell).loading);
    shell.fail_http(DETAIL);
    let view = shown(&shell);
    assert_eq!(view.error, None);
    assert_eq!(names(&view), ["Quercus agrifolia"]);
}

#[test]
fn an_answer_to_a_superseded_load_is_dropped() {
    let mut shell = viewing(&[]);
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    assert!(names(&shown(&shell)).is_empty());
    shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    assert_eq!(names(&shown(&shell)), ["Quercus agrifolia"]);
}

#[test]
fn only_the_latest_occurrences_looked_at_are_kept() {
    let mut shell = signed_in();
    for n in 0..30 {
        shell.send(Event::LoadIdentifications {
            uri: format!("at://other/occ/{n}"),
        });
    }
    let kept: Vec<String> = shell
        .view()
        .identifications
        .into_iter()
        .map(|d| d.uri)
        .collect();
    assert_eq!(kept.len(), 20);
    assert_eq!(kept.last().unwrap(), "at://other/occ/29");
}

#[test]
fn a_fresh_detail_updates_the_lists() {
    let mut shell = viewing(&[by_observer()]);
    let mut renamed = oak();
    renamed["effectiveTaxonomy"] = json!({"scientificName": "Quercus lobata", "rank": "species"});
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&renamed, &[by_observer()]));
    assert_eq!(
        shell.view().explore[0].scientific_name.as_deref(),
        Some("Quercus lobata")
    );
}

#[test]
fn signed_out_there_is_nothing_to_do_but_look() {
    let mut shell = started(None, true);
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    let view = shown(&shell);
    assert!(!view.can_agree);
    assert!(!view.can_withdraw);
    shell.send(Event::Agree { uri: OCC.into() });
    shell.send(Event::Identify {
        uri: OCC.into(),
        taxon: valley_oak(),
    });
    assert!(request(&shell, "POST", "/api/identifications").is_none());
}

#[test]
fn agreeing_posts_the_shown_name_as_mine() {
    let mut shell = viewing(&[by_observer()]);
    assert!(shown(&shell).can_agree);
    shell.send(Event::Agree { uri: OCC.into() });
    assert_eq!(shown(&shell).acting, Some(IdentificationAction::Agree));
    let (url, body) = request(&shell, "POST", "/api/identifications").unwrap();
    assert_eq!(url, "https://observ.ing/api/identifications");
    assert_eq!(
        body,
        json!({
            "occurrenceUri": OCC,
            "occurrenceCid": "c1",
            "scientificName": "Quercus agrifolia",
            "taxonRank": "species",
            "kingdom": "Plantae",
            "taxonId": "https://www.gbif.org/species/1",
        })
    );

    // A second tap does nothing while the first is being answered.
    shell.send(Event::Agree { uri: OCC.into() });
    shell.answer_json("/api/identifications", saved("mine"));
    assert!(request(&shell, "POST", "/api/identifications").is_none());

    // Shown at once, before the server has indexed it.
    let view = shown(&shell);
    assert_eq!(view.acting, None);
    assert_eq!(names(&view), ["Quercus agrifolia", "Quercus agrifolia"]);
    let mine = &view.identifications[1];
    assert!(mine.is_mine);
    assert_eq!(mine.identifier, "me.test");
    assert_eq!(mine.date, None);
    assert!(!view.can_agree);
    assert!(view.can_withdraw);
}

#[test]
fn there_is_nothing_to_agree_with_when_i_have_an_identification_or_there_is_no_name() {
    let mine = identification("mine", ME, "Quercus agrifolia", "2026-11-13T00:00:00Z");
    // Not the shown name, which can also be how the server puts the same one.
    let another = identification("another", ME, "Quercus lobata", "2026-11-13T00:00:00Z");
    for mine in [mine, another] {
        let mut shell = viewing(&[mine, by_observer()]);
        assert!(!shown(&shell).can_agree);
        shell.send(Event::Agree { uri: OCC.into() });
        assert!(request(&shell, "POST", "/api/identifications").is_none());
    }

    let mut shell = signed_in();
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&unidentified(OCC, "c1"), &[]));
    assert!(!shown(&shell).can_agree);
}

#[test]
fn suggesting_a_taxon_supersedes_my_last_one() {
    let mut shell = viewing(&[
        identification("mine", ME, "Quercus agrifolia", "2026-11-13T00:00:00Z"),
        by_observer(),
    ]);
    shell.send(Event::Identify {
        uri: OCC.into(),
        taxon: valley_oak(),
    });
    assert_eq!(shown(&shell).acting, Some(IdentificationAction::Identify));
    let (_, body) = request(&shell, "POST", "/api/identifications").unwrap();
    assert_eq!(body["scientificName"], "Quercus lobata");
    assert_eq!(body["taxonId"], "https://www.gbif.org/species/2");
    shell.answer_json("/api/identifications", saved("new"));
    let view = shown(&shell);
    assert_eq!(
        names(&view),
        ["Quercus agrifolia", "Quercus agrifolia", "Quercus lobata"]
    );
    assert!(view.identifications[1].is_superseded);
    assert!(!view.identifications[2].is_superseded);
}

#[test]
fn a_suggestion_leaves_out_what_the_taxon_lacks() {
    let mut shell = viewing(&[]);
    shell.send(Event::Identify {
        uri: OCC.into(),
        taxon: TaxonPick {
            scientific_name: "Quercus".into(),
            common_name: None,
            rank: String::new(),
            kingdom: None,
            taxon_id: None,
            photo_url: None,
        },
    });
    let (_, body) = request(&shell, "POST", "/api/identifications").unwrap();
    assert_eq!(
        body,
        json!({"occurrenceUri": OCC, "occurrenceCid": "c1", "scientificName": "Quercus"})
    );
}

#[test]
fn confirming_posts_my_identification_again_against_the_current_revision() {
    let mut mine = identification("mine", ME, "Quercus lobata", "2026-11-13T00:00:00Z");
    mine["changedSinceId"] = json!(["location"]);
    let mut shell = viewing(&[mine, by_observer()]);
    // Edited since, which a reload has shown.
    let mut edited = oak();
    edited["cid"] = json!("c2");
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", json!({"occurrences": [edited]}));

    shell.send(Event::ConfirmIdentification { uri: OCC.into() });
    assert_eq!(shown(&shell).acting, Some(IdentificationAction::Confirm));
    let (_, body) = request(&shell, "POST", "/api/identifications").unwrap();
    assert_eq!(
        body,
        json!({
            "occurrenceUri": OCC,
            "occurrenceCid": "c2",
            "scientificName": "Quercus lobata",
            "taxonRank": "species",
            "kingdom": "Plantae",
            "taxonId": "https://www.gbif.org/species/1",
        })
    );
    shell.answer_json("/api/identifications", saved("again"));
    let view = shown(&shell);
    assert!(view.identifications[1].is_superseded);
    assert_eq!(view.identifications[2].changed, None);
}

#[test]
fn withdrawing_deletes_my_latest_and_hides_it_at_once() {
    let mine = identification("mine", ME, "Quercus lobata", "2026-11-13T00:00:00Z");
    let mut shell = viewing(&[mine.clone(), by_observer()]);
    assert!(shown(&shell).can_withdraw);
    shell.send(Event::WithdrawIdentification { uri: OCC.into() });
    assert_eq!(shown(&shell).acting, Some(IdentificationAction::Withdraw));
    let (url, _) = request(&shell, "DELETE", "/api/identifications/").unwrap();
    assert_eq!(
        url,
        "https://observ.ing/api/identifications/at%3A%2F%2Fdid%3Aplc%3Ame%2Fid%2Fmine"
    );
    shell.answer_json("/api/identifications/", json!({"success": true}));
    let view = shown(&shell);
    assert_eq!(names(&view), ["Quercus agrifolia"]);
    assert!(!view.can_withdraw);
    assert!(view.can_agree);

    // The server can go on listing it for a moment.
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&oak(), &[mine, by_observer()]));
    assert_eq!(names(&shown(&shell)), ["Quercus agrifolia"]);
}

#[test]
fn a_refused_action_says_why_until_the_next() {
    let mut shell = viewing(&[by_observer()]);
    shell.send(Event::Agree { uri: OCC.into() });
    server_error(&mut shell, "/api/identifications", 400, "Unknown taxon");
    let view = shown(&shell);
    assert_eq!(view.acting, None);
    assert_eq!(view.action_error.as_deref(), Some("Unknown taxon"));
    assert_eq!(view.identifications.len(), 1);
    assert!(view.can_agree);

    shell.send(Event::Agree { uri: OCC.into() });
    assert_eq!(shown(&shell).action_error, None);
    shell.fail_http("/api/identifications");
    assert_eq!(
        shown(&shell).action_error.as_deref(),
        Some("Can't reach observ.ing.")
    );
}

#[test]
fn an_action_refused_as_unauthorized_signs_out() {
    let mut shell = viewing(&[by_observer()]);
    shell.send(Event::Agree { uri: OCC.into() });
    server_error(&mut shell, "/api/identifications", 401, "Not signed in");
    assert!(!shell.view().signed_in);
    assert_eq!(
        shown(&shell).action_error.as_deref(),
        Some("Sign in again to continue.")
    );
}

#[test]
fn a_new_identification_is_looked_for_until_the_server_lists_it_and_once_more() {
    let mut shell = viewing(&[by_observer()]);
    shell.send(Event::Agree { uri: OCC.into() });
    shell.answer_json("/api/identifications", saved("mine"));

    // Not indexed yet, so it stays as it was shown.
    assert!(shell.finish_delay());
    shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    assert_eq!(shown(&shell).identifications.len(), 2);
    assert_eq!(shown(&shell).identifications[1].date, None);

    assert!(shell.finish_delay());
    let mut indexed = identification("mine", ME, "Quercus agrifolia", "2026-11-13T00:00:00Z");
    indexed["cid"] = json!("cid-mine");
    let listed = detail(&oak(), &[indexed, by_observer()]);
    shell.answer_json(DETAIL, listed.clone());
    assert_eq!(shown(&shell).identifications.len(), 2);
    assert!(shown(&shell).identifications[1].date.is_some());

    // The community's name follows a moment after the identification.
    assert!(shell.finish_delay());
    shell.answer_json(DETAIL, listed);
    assert!(!shell.finish_delay());
}

#[test]
fn looking_for_a_change_the_server_never_indexes_stops() {
    let mut shell = viewing(&[by_observer()]);
    shell.send(Event::Agree { uri: OCC.into() });
    shell.answer_json("/api/identifications", saved("mine"));
    let mut checks = 0;
    while shell.finish_delay() {
        checks += 1;
        assert!(checks < 10);
        shell.answer_json(DETAIL, detail(&oak(), &[by_observer()]));
    }
    assert_eq!(checks, 5);
}

#[test]
fn an_unsent_edit_of_the_name_is_not_there_to_agree_with() {
    let mut mine = oak();
    mine["observer"]["did"] = json!(ME);
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json("/api/feeds/explore", json!({"occurrences": [mine]}));
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    shell.answer_json(DETAIL, detail(&mine, &[]));
    assert!(shown(&shell).can_agree);

    shell.send(Event::EditOccurrence {
        id: "e1".into(),
        uri: OCC.into(),
    });
    shell.send(Event::SetTaxon {
        id: "e1".into(),
        taxon: Some(valley_oak()),
    });
    shell.send(Event::SaveDraft { id: "e1".into() });
    assert!(!shown(&shell).can_agree);
}

#[test]
fn a_new_occurrence_waits_to_be_indexed_before_its_identifications_load() {
    let mut shell = uploaded_new_draft(Filters::default());
    let path = "/api/occurrences/at%3A%2F%2Fme%2Focc%2Fnew";
    shell.send(Event::LoadIdentifications { uri: NEW.into() });
    server_error(&mut shell, path, 404, "Occurrence not found");
    let view = shell.view().identifications.remove(0);
    assert!(view.loading);
    assert_eq!(view.error, None);

    // Indexed, which the user's own list shows.
    shell.answer_json("/api/profiles/did%3Aplc%3Ame/feed", indexed_upload());
    let occurrence = indexed_upload()["occurrences"][0].clone();
    shell.answer_json(path, detail(&occurrence, &[by_observer()]));
    let view = shell.view().identifications.remove(0);
    assert!(!view.loading);
    assert_eq!(view.identifications.len(), 1);
}

#[test]
fn an_occurrence_the_server_does_not_have_is_an_error() {
    let mut shell = signed_in();
    shell.send(Event::LoadIdentifications { uri: OCC.into() });
    server_error(&mut shell, DETAIL, 404, "Occurrence not found");
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("This observation is no longer on observ.ing.")
    );
}

#[test]
fn identifying_an_edit_not_yet_indexed_is_against_its_new_revision() {
    let mut shell = identified_by_edit();
    let uri = "at://me/occ/1";
    shell.send(Event::LoadIdentifications { uri: uri.into() });
    shell.answer_json(
        "/api/occurrences/at%3A%2F%2Fme%2Focc%2F1",
        detail(&unidentified(uri, "c1"), &[]),
    );
    shell.send(Event::Identify {
        uri: uri.into(),
        taxon: valley_oak(),
    });
    let (_, body) = request(&shell, "POST", "/api/identifications").unwrap();
    assert_eq!(body["occurrenceCid"], "c2");
}
