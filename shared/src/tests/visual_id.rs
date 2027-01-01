//! Suggestions of what is in an occurrence's or a draft's first photo.

use super::*;
use crate::{TaxonSuggestion, VisualIdSubject, VisualIdView};

fn take_photo_request(shell: &mut Shell) -> crux_core::Request<FileOperation> {
    let position = shell
        .effects
        .iter()
        .position(|e| {
            matches!(e, Effect::File(r)
                if matches!(r.operation, FileOperation::SubmitPhoto { .. }))
        })
        .expect("no pending photo to identify");
    let Some(Effect::File(request)) = shell.effects.remove(position) else {
        unreachable!()
    };
    request
}

fn answer_photo(shell: &mut Shell, result: FileResult) {
    take_photo_request(shell).resolve(result).unwrap();
    shell.settle();
}

fn response(body: &Json) -> FileResult {
    FileResult::Response {
        status: 200,
        body: body.to_string(),
    }
}

/// Signed in, with an occurrence in explore, asked what is in its photo.
fn asked() -> Shell {
    let mut shell = signed_in();
    shell.send(Event::RefreshExplore);
    shell.answer_json(
        "/api/feeds/explore",
        json!({"occurrences": [occurrence("at://me/occ/1", "Quercus agrifolia", None)]}),
    );
    shell.send(Event::IdentifyPhoto {
        subject: Some(VisualIdSubject::Occurrence("at://me/occ/1".into())),
    });
    shell
}

fn shown(shell: &Shell) -> VisualIdView {
    shell.view().visual_id.expect("asked about a photo")
}

fn oak_match() -> Json {
    json!({
        "id": "gbif:1",
        "taxonId": "https://www.gbif.org/species/1",
        "scientificName": "Quercus agrifolia",
        "commonName": "Coast Live Oak",
        "photoUrl": "http://commons.wikimedia.org/oak.jpg",
        "rank": "species",
        "kingdom": "Plantae",
        "source": "gbif",
    })
}

#[test]
fn the_first_photo_is_sent_with_where_it_was_taken() {
    let mut shell = asked();
    assert!(shown(&shell).loading);
    let request = take_photo_request(&mut shell);
    let FileOperation::SubmitPhoto {
        url,
        token,
        json,
        photo_url,
        max_pixels,
    } = &request.operation
    else {
        panic!()
    };
    assert_eq!(url, "https://observ.ing/api/species-id");
    assert_eq!(token, "tok");
    assert_eq!(
        photo_url,
        "https://observ.ing/media/blob/did:plc:me/bafyone"
    );
    assert_eq!(*max_pixels, 1024);
    let body: Json = serde_json::from_str(json).unwrap();
    assert_eq!(
        body,
        json!({"latitude": 37.5, "longitude": -122.25, "limit": 5})
    );
}

#[test]
fn a_drafts_photo_is_sent_from_the_device() {
    let mut shell = signed_in();
    new_located_draft(&mut shell, "d1");
    shell.send(Event::IdentifyPhoto {
        subject: Some(VisualIdSubject::Draft("d1".into())),
    });
    let request = take_photo_request(&mut shell);
    let FileOperation::SubmitPhoto {
        json, photo_url, ..
    } = &request.operation
    else {
        panic!()
    };
    assert_eq!(photo_url, "file:///photos/d1.jpg");
    let body: Json = serde_json::from_str(json).unwrap();
    assert_eq!(body["latitude"], 37.8);
}

#[test]
fn species_come_with_their_match_and_how_alike_they_are() {
    let mut shell = asked();
    answer_photo(
        &mut shell,
        response(&json!({
            "suggestions": [
                {"scientificName": "Quercus agrifolia", "confidence": 0.914, "inRange": true,
                    "taxonMatch": oak_match()},
                {"scientificName": "Quercus ilex", "confidence": 0.42, "inRange": false,
                    "commonName": "Holm Oak", "kingdom": "Plantae"},
            ],
            "modelVersion": "x", "inferenceTimeMs": 1,
        })),
    );
    let view = shown(&shell);
    assert!(!view.loading);
    assert_eq!(view.error, None);
    assert_eq!(view.broader, None);
    assert_eq!(
        view.suggestions,
        [
            TaxonSuggestion {
                taxon: TaxonPick {
                    photo_url: Some("https://commons.wikimedia.org/oak.jpg".into()),
                    ..live_oak()
                },
                name_parts: vec![italic("Quercus agrifolia")],
                score: "91%".into(),
            },
            TaxonSuggestion {
                taxon: TaxonPick {
                    scientific_name: "Quercus ilex".into(),
                    common_name: Some("Holm Oak".into()),
                    rank: "species".into(),
                    kingdom: Some("Plantae".into()),
                    taxon_id: None,
                    photo_url: None,
                },
                name_parts: vec![italic("Quercus ilex")],
                score: "42% · out of range".into(),
            },
        ]
    );
}

#[test]
fn a_broader_taxon_comes_apart_from_the_species() {
    let mut shell = asked();
    answer_photo(
        &mut shell,
        response(&json!({
            "suggestions": [{"scientificName": "Quercus agrifolia", "confidence": 0.3}],
            "fallback": {"rank": "genus", "scientificName": "Quercus", "confidence": 0.62,
                "commonName": "Oaks", "kingdom": "Plantae", "taxonMatch": null},
            "modelVersion": "x", "inferenceTimeMs": 1,
        })),
    );
    let view = shown(&shell);
    let broader = view.broader.unwrap();
    assert_eq!(broader.taxon.scientific_name, "Quercus");
    assert_eq!(broader.taxon.common_name.as_deref(), Some("Oaks"));
    assert_eq!(broader.taxon.rank, "genus");
    assert_eq!(broader.score, "62% likely");
    assert_eq!(view.suggestions[0].score, "30%");
}

#[test]
fn a_photo_that_cant_be_looked_at_says_why() {
    let mut shell = asked();
    answer_photo(
        &mut shell,
        FileResult::Response {
            status: 503,
            body: r#"{"error":"Species ID is not available"}"#.into(),
        },
    );
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("Species ID is not available")
    );

    let mut shell = asked();
    answer_photo(
        &mut shell,
        FileResult::Failed {
            message: "timed out".into(),
        },
    );
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("Can't reach observ.ing.")
    );

    let mut shell = asked();
    answer_photo(
        &mut shell,
        FileResult::Unsendable {
            message: "The photo is missing.".into(),
        },
    );
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("The photo is missing.")
    );
}

#[test]
fn an_answer_for_a_photo_no_longer_asked_about_is_dropped() {
    let mut shell = asked();
    let mut old = take_photo_request(&mut shell);
    shell.send(Event::IdentifyPhoto { subject: None });
    assert_eq!(shell.view().visual_id, None);
    old.resolve(response(
        &json!({"suggestions": [], "modelVersion": "x", "inferenceTimeMs": 1}),
    ))
    .unwrap();
    shell.settle();
    assert_eq!(shell.view().visual_id, None);
}

#[test]
fn an_expired_session_signs_out_when_asking() {
    let mut shell = asked();
    answer_photo(
        &mut shell,
        FileResult::Response {
            status: 401,
            body: String::new(),
        },
    );
    assert!(!shell.view().signed_in);
    assert_eq!(
        shown(&shell).error.as_deref(),
        Some("Sign in again to continue.")
    );
}

#[test]
fn nothing_is_asked_offline() {
    let mut shell = asked();
    shell.send(Event::IdentifyPhoto { subject: None });
    shell.send(Event::ConnectivityChanged { online: false });
    shell.effects.clear();
    shell.send(Event::IdentifyPhoto {
        subject: Some(VisualIdSubject::Occurrence("at://me/occ/1".into())),
    });
    let view = shown(&shell);
    assert!(!view.loading);
    assert_eq!(view.error.as_deref(), Some("Can't reach observ.ing."));
    assert!(shell.effects.is_empty());
}
