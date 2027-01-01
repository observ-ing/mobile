use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{OTHER_DID, Seed, USER_DID, contract::Contract, router};

const UNIDENTIFIED: &str = "at://did:plc:fake-me/bio.lexicons.temp.v0-1.occurrence/unidentified";
const SQUIRREL: &str = "at://did:plc:fake-other/bio.lexicons.temp.v0-1.occurrence/squirrel";

async fn send(app: &Router, method: Method, url: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(url)
        .header("authorization", "Bearer fake-token");
    if body.is_some() {
        request = request.header("content-type", "application/json");
    }
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

async fn get(app: &Router, url: &str) -> Value {
    let (status, body) = send(app, Method::GET, url, None).await;
    assert_eq!(status, StatusCode::OK, "{url}: {body}");
    body
}

fn edit(uri: &str, name: Option<&str>) -> Value {
    let mut body = json!({"uri": uri, "latitude": 37.8, "longitude": -122.25});
    if let Some(name) = name {
        body["scientificName"] = json!(name);
        body["taxonRank"] = json!("species");
    }
    body
}

fn uris(list: &Value) -> Vec<&str> {
    list["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["uri"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn responses_match_the_spec_and_the_app_reads_them() {
    let app = router(Seed::sample());
    let contract = Contract::bundled();
    let check = |path: &str, method: &str, body: &Value| {
        contract
            .check_response(method, path, body)
            .unwrap_or_else(|e| panic!("{method} {path} {e}: {body}"));
    };

    let me = get(&app, "/oauth/me").await;
    check("/oauth/me", "get", &me);
    serde_json::from_value::<shared::api::MeResponse>(me).unwrap();

    let explore = get(&app, "/api/feeds/explore?limit=30").await;
    check("/api/feeds/explore", "get", &explore);
    let list: shared::api::OccurrenceList = serde_json::from_value(explore).unwrap();
    assert_eq!(list.occurrences.len(), 3);

    let feed = get(&app, &format!("/api/profiles/{USER_DID}/feed?limit=30")).await;
    check("/api/profiles/{did}/feed", "get", &feed);
    serde_json::from_value::<shared::api::OccurrenceList>(feed).unwrap();

    let bbox = get(
        &app,
        "/api/occurrences/bbox?minLat=37&minLng=-123&maxLat=38&maxLng=-122&limit=500",
    )
    .await;
    check("/api/occurrences/bbox", "get", &bbox);
    serde_json::from_value::<shared::api::OccurrenceList>(bbox).unwrap();

    let taxa = get(&app, "/api/taxa/search?q=oak").await;
    check("/api/taxa/search", "get", &taxa);
    let taxa: shared::api::TaxaResponse = serde_json::from_value(taxa).unwrap();
    assert!(
        taxa.results
            .iter()
            .any(|t| t.scientific_name == "Quercus agrifolia")
    );

    let (status, saved) = send(
        &app,
        Method::PUT,
        "/api/occurrences",
        Some(edit(UNIDENTIFIED, None)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    check("/api/occurrences", "put", &saved);

    let created = json!({"latitude": 37.8, "longitude": -122.25, "eventDate": "2026-11-16"});
    let (status, saved) = send(&app, Method::POST, "/api/occurrences", Some(created)).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    check("/api/occurrences", "post", &saved);

    let preferences = get(&app, "/api/user/preferences").await;
    check("/api/user/preferences", "get", &preferences);
    serde_json::from_value::<shared::api::Preferences>(preferences).unwrap();
    // Not in the spec, so only read.
    let account = get(&app, "/api/inat/account").await;
    serde_json::from_value::<shared::api::InatAccount>(account).unwrap();
}

#[tokio::test]
async fn a_seeded_inaturalist_account_is_linked_with_its_preferences() {
    let app = router(Seed::sample());
    let account = get(&app, "/api/inat/account").await;
    assert_eq!(account["login"], Value::Null);
    let preferences = get(&app, "/api/user/preferences").await;
    assert_eq!(preferences["crosspostInaturalist"], Value::Null);

    let seed = json!({"inat": {"login": "me_on_inat", "crosspost": true, "requirePhotos": false}});
    let (status, _) = send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let account = get(&app, "/api/inat/account").await;
    assert_eq!(account["enabled"], true);
    assert_eq!(account["login"], "me_on_inat");
    let preferences = get(&app, "/api/user/preferences").await;
    assert_eq!(preferences["crosspostInaturalist"], true);
    assert_eq!(preferences["crosspostInaturalistRequirePhotos"], false);
}

#[tokio::test]
async fn creates_asked_to_be_posted_to_inaturalist_are_listed() {
    let app = router(Seed::default());
    let body = |crosspost: bool| {
        let mut body = json!({"latitude": 37.8, "longitude": -122.25});
        body["crosspostToInaturalist"] = json!(crosspost);
        body
    };
    let (_, posted) = send(&app, Method::POST, "/api/occurrences", Some(body(true))).await;
    send(&app, Method::POST, "/api/occurrences", Some(body(false))).await;
    let state = get(&app, "/fake/state").await;
    assert_eq!(state["crossposted"], json!([posted["uri"]]));
}

#[tokio::test]
async fn a_retried_create_is_posted_to_inaturalist_once() {
    let app = router(Seed {
        lose_answers: 1,
        ..Seed::default()
    });
    let body = json!({
        "rkey": RKEY,
        "latitude": 37.8,
        "longitude": -122.25,
        "crosspostToInaturalist": true,
    });
    for _ in 0..2 {
        send(&app, Method::POST, "/api/occurrences", Some(body.clone())).await;
    }
    let state = get(&app, "/fake/state").await;
    let crossposted = state["crossposted"].as_array().unwrap();
    assert_eq!(crossposted.len(), 1, "{crossposted:?}");
}

#[tokio::test]
async fn an_edit_held_from_indexing_shows_only_once_indexed() {
    let app = router(Seed {
        hold_indexing: true,
        ..Seed::sample()
    });
    let (status, saved) = send(
        &app,
        Method::PUT,
        "/api/occurrences",
        Some(edit(UNIDENTIFIED, Some("Quercus agrifolia"))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let feed = get(&app, &format!("/api/profiles/{USER_DID}/feed")).await;
    let shown = &feed["occurrences"][0];
    assert_eq!(shown["uri"], UNIDENTIFIED);
    assert_ne!(shown["cid"], saved["cid"]);
    assert!(shown["effectiveTaxonomy"].is_null());

    let (status, _) = send(&app, Method::POST, "/fake/index", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let feed = get(&app, &format!("/api/profiles/{USER_DID}/feed")).await;
    let shown = &feed["occurrences"][0];
    assert_eq!(shown["cid"], saved["cid"]);
    assert_eq!(
        shown["effectiveTaxonomy"]["vernacularName"],
        "Coast Live Oak"
    );
}

#[tokio::test]
async fn an_edit_without_a_name_keeps_the_identification() {
    let app = router(Seed::sample());
    let oak = UNIDENTIFIED.replace("unidentified", "oak");
    let (status, saved) = send(
        &app,
        Method::PUT,
        "/api/occurrences",
        Some(edit(&oak, None)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let feed = get(&app, &format!("/api/profiles/{USER_DID}/feed")).await;
    let shown = feed["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["uri"] == oak.as_str())
        .unwrap();
    assert_eq!(shown["cid"], saved["cid"]);
    assert_eq!(
        shown["effectiveTaxonomy"]["scientificName"],
        "Quercus agrifolia"
    );
}

#[tokio::test]
async fn a_seeded_event_time_gives_a_valid_creation_time() {
    let app = router(Seed::sample());
    let seed = json!({"occurrences": [
        {"rkey": "timed", "eventDate": "2026-11-10T09:30:00-08:00"},
    ]});
    let (status, _) = send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(
        explore["occurrences"][0]["createdAt"],
        "2026-11-10T12:00:00Z"
    );
}

#[tokio::test]
async fn writes_the_spec_rejects_are_refused() {
    let app = router(Seed::sample());
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/occurrences",
        Some(json!({"longitude": -122.25})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["error"].as_str().unwrap().contains("latitude"),
        "{body}"
    );
}

#[tokio::test]
async fn writes_need_a_token_and_the_users_own_occurrence() {
    let app = router(Seed::sample());
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/occurrences")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"latitude": 1.0, "longitude": 1.0}).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let (status, _) = send(
        &app,
        Method::PUT,
        "/api/occurrences",
        Some(edit(SQUIRREL, None)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

const RKEY: &str = "3n252ecvddasb";

/// Create an occurrence with these remarks, under `rkey` if given.
async fn create(app: &Router, rkey: Option<&str>, remarks: &str) -> (StatusCode, Value) {
    let mut body = json!({"latitude": 37.8, "longitude": -122.25, "occurrenceRemarks": remarks});
    if let Some(rkey) = rkey {
        body["rkey"] = json!(rkey);
    }
    send(app, Method::POST, "/api/occurrences", Some(body)).await
}

#[tokio::test]
async fn a_create_is_saved_under_the_key_the_client_chose() {
    let app = router(Seed::default());
    let (status, saved) = create(&app, Some(RKEY), "first").await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let uri = format!("at://{USER_DID}/bio.lexicons.temp.v0-1.occurrence/{RKEY}");
    assert_eq!(saved["uri"], uri);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(uris(&explore), vec![uri.as_str()]);
}

#[tokio::test]
async fn a_create_with_a_key_already_used_applies_to_that_occurrence() {
    let app = router(Seed::default());
    let (_, first) = create(&app, Some(RKEY), "first").await;
    let (status, again) = create(&app, Some(RKEY), "again").await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(again["uri"], first["uri"]);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(uris(&explore).len(), 1);
    assert_eq!(explore["occurrences"][0]["occurrenceRemarks"], "again");

    // Without a key, each create is another occurrence.
    for _ in 0..2 {
        create(&app, None, "keyless").await;
    }
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(uris(&explore).len(), 3);
}

#[tokio::test]
async fn a_create_whose_answer_is_lost_is_still_saved() {
    let app = router(Seed {
        lose_answers: 1,
        ..Seed::default()
    });
    let (status, _) = create(&app, Some(RKEY), "first").await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(uris(&explore).len(), 1);

    let (status, _) = create(&app, Some(RKEY), "first").await;
    assert_eq!(status, StatusCode::OK);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(uris(&explore).len(), 1);
}

#[tokio::test]
async fn explore_filters_by_observer_and_taxon() {
    let app = router(Seed::sample());
    let theirs = get(&app, &format!("/api/feeds/explore?observer={OTHER_DID}")).await;
    assert_eq!(uris(&theirs), vec![SQUIRREL]);
    let oaks = get(&app, "/api/feeds/explore?taxon=quercus").await;
    assert_eq!(uris(&oaks).len(), 1);
}

#[tokio::test]
async fn reset_replaces_the_occurrences() {
    let app = router(Seed::sample());
    let seed = json!({"occurrences": [{"rkey": "only", "scientificName": null}]});
    let (status, _) = send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let explore = get(&app, "/api/feeds/explore").await;
    assert_eq!(
        uris(&explore),
        vec!["at://did:plc:fake-me/bio.lexicons.temp.v0-1.occurrence/only"]
    );
}

#[tokio::test]
async fn the_contract_rejects_a_response_missing_a_required_field() {
    let app = router(Seed::sample());
    let mut explore = get(&app, "/api/feeds/explore").await;
    explore["occurrences"][0]
        .as_object_mut()
        .unwrap()
        .remove("qualityIssues");
    explore["occurrences"][1]["location"]["latitude"] = json!("north");
    let error = Contract::bundled()
        .check_response("get", "/api/feeds/explore", &explore)
        .unwrap_err();
    assert!(error.contains("qualityIssues"), "{error}");
    assert!(error.contains("/occurrences/1"), "{error}");
}

#[tokio::test]
async fn seeded_photos_are_served_and_an_edit_keeps_the_retained_ones() {
    let app = router(Seed::sample());
    let seed = json!({"occurrences": [{"rkey": "photos", "photos": 2}]});
    send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    let explore = get(&app, "/api/feeds/explore").await;
    Contract::bundled()
        .check_response("get", "/api/feeds/explore", &explore)
        .unwrap();
    let list: shared::api::OccurrenceList = serde_json::from_value(explore).unwrap();
    let images = &list.occurrences[0].images;
    assert_eq!(images.len(), 2);

    let path = images[0].url.trim_start_matches("http://localhost");
    let response = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    assert_eq!(response.headers()["content-type"], "image/png");

    let uri = &list.occurrences[0].uri;
    let mut body = edit(uri, None);
    body["retainedBlobCids"] = json!([images[1].cid()]);
    let (status, _) = send(&app, Method::PUT, "/api/occurrences", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    let explore = get(&app, "/api/feeds/explore").await;
    let list: shared::api::OccurrenceList = serde_json::from_value(explore).unwrap();
    assert_eq!(list.occurrences[0].images, vec![images[1].clone()]);
}

#[tokio::test]
async fn an_edit_puts_the_photos_in_its_photo_order() {
    let app = router(Seed::sample());
    let seed = json!({"occurrences": [{"rkey": "photos", "photos": 3}]});
    send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    let list: shared::api::OccurrenceList =
        serde_json::from_value(get(&app, "/api/feeds/explore").await).unwrap();
    let images = &list.occurrences[0].images;

    let mut body = edit(&list.occurrences[0].uri, None);
    // The order says which stay, whatever retainedBlobCids says.
    body["retainedBlobCids"] = json!([images[0].cid()]);
    body["photoOrder"] = json!([{"retained": images[2].cid()}, {"retained": images[0].cid()}]);
    let (status, _) = send(&app, Method::PUT, "/api/occurrences", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    let list: shared::api::OccurrenceList =
        serde_json::from_value(get(&app, "/api/feeds/explore").await).unwrap();
    assert_eq!(
        list.occurrences[0].images,
        vec![images[2].clone(), images[0].clone()]
    );
}

fn delete_url(uri: &str) -> String {
    format!(
        "/api/occurrences/{}",
        uri.replace(':', "%3A").replace('/', "%2F")
    )
}

#[tokio::test]
async fn a_delete_held_from_indexing_drops_the_occurrence_only_once_indexed() {
    let app = router(Seed {
        hold_indexing: true,
        ..Seed::sample()
    });
    let (status, body) = send(&app, Method::DELETE, &delete_url(UNIDENTIFIED), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    Contract::bundled()
        .check_response("delete", "/api/occurrences/{uri}", &body)
        .unwrap();
    assert!(uris(&get(&app, "/api/feeds/explore").await).contains(&UNIDENTIFIED));

    send(&app, Method::POST, "/fake/index", None).await;
    assert!(!uris(&get(&app, "/api/feeds/explore").await).contains(&UNIDENTIFIED));
    let (status, _) = send(&app, Method::DELETE, &delete_url(UNIDENTIFIED), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deleting_needs_a_token_and_the_users_own_occurrence() {
    let app = router(Seed::sample());
    let request = Request::builder()
        .method(Method::DELETE)
        .uri(delete_url(UNIDENTIFIED))
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let (status, _) = send(&app, Method::DELETE, &delete_url(SQUIRREL), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(uris(&get(&app, "/api/feeds/explore").await).contains(&SQUIRREL));
}

fn many(count: usize) -> Value {
    let occurrences: Vec<Value> = (0..count)
        .map(|i| json!({"rkey": format!("n{i}")}))
        .collect();
    json!({"occurrences": occurrences})
}

#[tokio::test]
async fn explore_pages_its_results() {
    let app = router(Seed::sample());
    send(&app, Method::POST, "/fake/reset", Some(many(5))).await;
    let first = get(&app, "/api/feeds/explore?limit=3").await;
    assert_eq!(uris(&first).len(), 3);
    let cursor = first["cursor"].as_str().unwrap();
    let second = get(&app, &format!("/api/feeds/explore?limit=3&cursor={cursor}")).await;
    assert_eq!(uris(&second).len(), 2);
    assert!(second["cursor"].is_null());
    assert!(!uris(&second).iter().any(|u| uris(&first).contains(u)));
}

#[tokio::test]
async fn held_pages_wait_for_release() {
    let app = router(Seed::sample());
    let mut seed = many(5);
    seed["holdPages"] = json!(true);
    send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    let first = get(&app, "/api/feeds/explore?limit=3").await;
    let url = format!(
        "/api/feeds/explore?limit=3&cursor={}",
        first["cursor"].as_str().unwrap()
    );
    let next = tokio::spawn({
        let app = app.clone();
        async move { get(&app, &url).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(!next.is_finished());
    let (status, _) = send(&app, Method::POST, "/fake/pages", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(uris(&next.await.unwrap()).len(), 2);
}

fn encoded(uri: &str) -> String {
    uri.replace(':', "%3A").replace('/', "%2F")
}

async fn detail(app: &Router, uri: &str) -> Value {
    get(app, &format!("/api/occurrences/{}", encoded(uri))).await
}

/// What the detail's identifications say, newest first.
fn names(detail: &Value) -> Vec<&str> {
    detail["identifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["scientific_name"].as_str().unwrap())
        .collect()
}

async fn identify(app: &Router, uri: &str, name: &str) -> Value {
    let cid = detail(app, uri).await["occurrence"]["cid"].clone();
    let body = json!({
        "occurrenceUri": uri, "occurrenceCid": cid, "scientificName": name, "taxonRank": "species",
    });
    let (status, saved) = send(app, Method::POST, "/api/identifications", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    saved
}

#[tokio::test]
async fn identifications_match_the_spec_and_the_app_reads_them() {
    let app = router(Seed::sample());
    let contract = Contract::bundled();
    let shown = detail(&app, SQUIRREL).await;
    contract
        .check_response("get", "/api/occurrences/{uri}", &shown)
        .unwrap();
    let read: shared::api::OccurrenceDetail = serde_json::from_value(shown).unwrap();
    assert_eq!(read.identifications[0].scientific_name, "Sciurus griseus");
    assert_eq!(read.identifications[0].identifier.did, OTHER_DID);

    let saved = identify(&app, SQUIRREL, "Quercus agrifolia").await;
    contract
        .check_response("post", "/api/identifications", &saved)
        .unwrap();
    let shown = detail(&app, SQUIRREL).await;
    assert_eq!(names(&shown), ["Quercus agrifolia", "Sciurus griseus"]);
    assert_eq!(shown["identifications"][0]["uri"], saved["uri"]);
    assert_eq!(shown["identifications"][0]["did"], USER_DID);

    let url = format!(
        "/api/identifications/{}",
        encoded(saved["uri"].as_str().unwrap())
    );
    let (status, body) = send(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    contract
        .check_response("delete", "/api/identifications/{uri}", &body)
        .unwrap();
    assert_eq!(names(&detail(&app, SQUIRREL).await), ["Sciurus griseus"]);

    let (status, _) = send(
        &app,
        Method::GET,
        &format!("/api/occurrences/{}", encoded("at://x/y/z")),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_name_is_what_most_identifiers_last_said() {
    let app = router(Seed::sample());
    let seed = json!({"occurrences": [{
        "rkey": "squirrel", "mine": false, "scientificName": "Quercus lobata",
        "identifications": [
            {"scientificName": "Quercus agrifolia", "by": "third"},
            {"scientificName": "Quercus agrifolia", "by": "third"},
        ],
    }]});
    let (status, body) = send(&app, Method::POST, "/fake/reset", Some(seed)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let name = |detail: &Value| {
        detail["occurrence"]["effectiveTaxonomy"]["scientificName"]
            .as_str()
            .unwrap()
            .to_string()
    };
    // One each, however often the third person says it.
    assert_eq!(name(&detail(&app, SQUIRREL).await), "Quercus lobata");
    identify(&app, SQUIRREL, "Quercus agrifolia").await;
    assert_eq!(name(&detail(&app, SQUIRREL).await), "Quercus agrifolia");
}

#[tokio::test]
async fn an_identification_held_from_indexing_shows_only_once_indexed() {
    let app = router(Seed {
        hold_indexing: true,
        ..Seed::sample()
    });
    identify(&app, SQUIRREL, "Quercus agrifolia").await;
    assert_eq!(names(&detail(&app, SQUIRREL).await).len(), 1);
    send(&app, Method::POST, "/fake/index", None).await;
    assert_eq!(names(&detail(&app, SQUIRREL).await).len(), 2);
}

#[tokio::test]
async fn an_edit_marks_what_changed_since_each_identification() {
    let app = router(Seed::sample());
    let oak = UNIDENTIFIED.replace("unidentified", "oak");
    let mut moved = edit(&oak, Some("Quercus agrifolia"));
    moved["latitude"] = json!(38.0);
    moved["eventDate"] = json!("2026-11-09");
    send(&app, Method::PUT, "/api/occurrences", Some(moved)).await;
    let shown = detail(&app, &oak).await;
    // The name was the user's already, so it isn't another identification.
    assert_eq!(names(&shown), ["Quercus agrifolia"]);
    assert_eq!(
        shown["identifications"][0]["changedSinceId"],
        json!(["location"])
    );
    identify(&app, &oak, "Quercus agrifolia").await;
    let shown = detail(&app, &oak).await;
    assert_eq!(shown["identifications"][0]["changedSinceId"], json!([]));
}

#[tokio::test]
async fn only_ones_own_identifications_can_be_withdrawn() {
    let app = router(Seed::sample());
    let shown = detail(&app, SQUIRREL).await;
    let theirs = shown["identifications"][0]["uri"].as_str().unwrap();
    let url = format!("/api/identifications/{}", encoded(theirs));
    let (status, _) = send(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_jpeg_gets_suggestions_of_what_is_in_it() {
    let app = router(Seed::sample());
    let ask = |image: &str| json!({"image": image, "latitude": 37.8, "longitude": -122.25});
    let (status, body) = send(
        &app,
        Method::POST,
        "/api/species-id",
        Some(ask("/9j/4AAQSkZJRg==")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    Contract::bundled()
        .check_response("post", "/api/species-id", &body)
        .unwrap();
    let read: shared::api::SpeciesId = serde_json::from_value(body).unwrap();
    assert_eq!(read.fallback.unwrap().scientific_name, "Quercus");
    assert_eq!(read.suggestions[1].in_range, Some(false));

    // The start of a PNG, which the apps should have converted.
    let (status, _) = send(
        &app,
        Method::POST,
        "/api/species-id",
        Some(ask("iVBORw0KGgo=")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
