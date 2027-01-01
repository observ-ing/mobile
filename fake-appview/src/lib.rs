//! A stand-in for the observ.ing appview, for driving the apps end to end
//! without a real account or server.
//!
//! It serves the endpoints the apps use, shaped like the real server's
//! responses and checked against its OpenAPI spec (see [`contract`]). Any
//! bearer token counts as the signed-in user [`USER_DID`]. Write bodies the
//! spec rejects are answered with a 400, so a run also catches the apps
//! drifting from the API; query parameters aren't checked.
//!
//! The real appview indexes a write a moment after saving it, from the
//! firehose. The fake indexes writes at once unless told to hold them, so a
//! test can see what the apps show in between.
//!
//! Control endpoints, under `/fake`:
//! - `POST /fake/reset` replaces everything with the [`Seed`] in the body, or
//!   with [`Seed::sample`] when there is no body.
//! - `POST /fake/index` indexes the writes and deletions being held.
//! - `POST /fake/pages` answers the requests for later pages of Explore being
//!   held, and any made after.
//! - `GET /fake/state` shows what is indexed and what is held.
//!
//! Creates asked to be posted to iNaturalist are listed in `/fake/state`,
//! and the account they would go to is seeded (see [`SeedInat`]).
//!
//! Identifications can be seeded, and made and withdrawn by the user. An
//! occurrence goes by the name most of its identifiers last gave it. Visual
//! ID always sees an oak, in any JPEG.
//!
//! Photos sent with a write are accepted and dropped. Occurrences have only
//! the photos they were seeded with, all the same picture, served under
//! `/media/blob` and `/media/thumb`.

pub mod contract;

use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::contract::Contract;

/// The signed-in user, whichever token the app sends.
pub const USER_DID: &str = "did:plc:fake-me";
pub const USER_HANDLE: &str = "me.test";
/// Someone else, whose occurrences the user can see but not edit.
pub const OTHER_DID: &str = "did:plc:fake-other";
/// A third person, who only identifies.
pub const THIRD_DID: &str = "did:plc:fake-third";
const COLLECTION: &str = "bio.lexicons.temp.v0-1.occurrence";
const IDENTIFICATION_COLLECTION: &str = "bio.lexicons.temp.v0-1.identification";
/// The day writes are made on.
const TODAY: &str = "2026-11-16";

struct Taxon {
    scientific_name: &'static str,
    common_name: &'static str,
    rank: &'static str,
    kingdom: &'static str,
    gbif_id: u32,
}

/// What taxon search finds.
const TAXA: &[Taxon] = &[
    Taxon {
        scientific_name: "Quercus agrifolia",
        common_name: "Coast Live Oak",
        rank: "species",
        kingdom: "Plantae",
        gbif_id: 2_878_688,
    },
    Taxon {
        scientific_name: "Quercus lobata",
        common_name: "Valley Oak",
        rank: "species",
        kingdom: "Plantae",
        gbif_id: 2_878_340,
    },
    Taxon {
        scientific_name: "Quercus",
        common_name: "Oaks",
        rank: "genus",
        kingdom: "Plantae",
        gbif_id: 2_877_951,
    },
    Taxon {
        scientific_name: "Sciurus griseus",
        common_name: "Western Gray Squirrel",
        rank: "species",
        kingdom: "Animalia",
        gbif_id: 8_211_070,
    },
];

fn taxon(scientific_name: &str) -> Option<&'static Taxon> {
    TAXA.iter().find(|t| t.scientific_name == scientific_name)
}

impl Taxon {
    /// As taxon search serves it.
    fn to_json(&self) -> Value {
        json!({
            "id": format!("gbif:{}", self.gbif_id),
            "taxonId": format!("https://www.gbif.org/species/{}", self.gbif_id),
            "scientificName": self.scientific_name,
            "commonName": self.common_name,
            "photoUrl": null,
            "rank": self.rank,
            "kingdom": self.kingdom,
            "source": "gbif",
        })
    }
}

/// A name and what places it, as an identification gives it.
#[derive(Clone, Debug)]
struct Name {
    scientific_name: String,
    rank: Option<String>,
    kingdom: Option<String>,
    taxon_id: Option<String>,
}

impl Name {
    fn known(scientific_name: &str) -> Self {
        let known = taxon(scientific_name);
        Self {
            scientific_name: scientific_name.to_string(),
            rank: known.map(|t| t.rank.to_string()),
            kingdom: known.map(|t| t.kingdom.to_string()),
            taxon_id: known.map(|t| format!("https://www.gbif.org/species/{}", t.gbif_id)),
        }
    }
}

#[derive(Clone, Debug)]
struct Identification {
    uri: String,
    cid: String,
    identifier: &'static str,
    /// The revision of the occurrence it is of.
    subject_cid: String,
    name: Name,
    date: String,
    /// What has changed on the occurrence since.
    changed: Vec<String>,
}

#[derive(Clone, Debug)]
struct Occurrence {
    uri: String,
    cid: String,
    observer: &'static str,
    /// Oldest first.
    identifications: Vec<Identification>,
    event_date: Option<String>,
    latitude: f64,
    longitude: f64,
    uncertainty_meters: Option<i64>,
    remarks: Option<String>,
    created_at: String,
    /// The blob CIDs of its photos.
    images: Vec<String>,
}

impl Occurrence {
    /// As the appview serves it, with photo URLs under `origin`.
    fn to_json(&self, origin: &str) -> Value {
        let name = self.name();
        let taxonomy = name.map(|i| {
            json!({
                "scientificName": i.scientific_name,
                "taxonId": i.taxon_id,
                "vernacularName": taxon(&i.scientific_name).map(|t| t.common_name),
                "rank": i.rank,
                "kingdom": i.kingdom,
            })
        });
        let mut issues = vec![];
        if self.images.is_empty() {
            issues.push("MISSING_MEDIA");
        }
        if name.is_none() {
            issues.push("NO_CONSENSUS_ID");
        }
        json!({
            "uri": self.uri,
            "cid": self.cid,
            "observer": profile(self.observer),
            "communityId": name.map(|n| &n.scientific_name),
            "effectiveTaxonomy": taxonomy,
            "identificationCount": self.identifications.len(),
            "eventDate": self.event_date,
            "location": {
                "latitude": self.latitude,
                "longitude": self.longitude,
                "uncertaintyMeters": self.uncertainty_meters,
            },
            "occurrenceRemarks": self.remarks,
            "images": self
                .images
                .iter()
                .map(|cid| json!({"url": format!("{origin}/media/blob/{}/{cid}", self.observer)}))
                .collect::<Vec<_>>(),
            "externalRecords": [],
            "createdAt": self.created_at,
            "likeCount": 0,
            "viewerHasLiked": false,
            "qualityIssues": issues,
        })
    }

    /// The name most identifiers last gave it, or of those as common, the
    /// one given first.
    fn name(&self) -> Option<&Name> {
        let standing: Vec<&Name> = self
            .identifications
            .iter()
            .enumerate()
            .filter(|(n, i)| {
                let later = &self.identifications[n + 1..];
                !later.iter().any(|l| l.identifier == i.identifier)
            })
            .map(|(_, i)| &i.name)
            .collect();
        let votes = |name: &Name| {
            let same = |n: &&&Name| n.scientific_name == name.scientific_name;
            standing.iter().filter(same).count()
        };
        // Of several as common, `max_by_key` takes the last.
        standing.iter().rev().copied().max_by_key(|n| votes(n))
    }

    fn scientific_name(&self) -> &str {
        self.name().map_or("", |n| n.scientific_name.as_str())
    }

    /// Identify it, on `day`, unless it's by someone who last said the same
    /// and `again` is false.
    fn identify(
        &mut self,
        cid: String,
        identifier: &'static str,
        name: Name,
        day: &str,
        again: bool,
    ) {
        let last = self
            .identifications
            .iter()
            .rev()
            .find(|i| i.identifier == identifier);
        if !again && last.is_some_and(|i| i.name.scientific_name == name.scientific_name) {
            return;
        }
        self.identifications.push(Identification {
            uri: format!("at://{identifier}/{IDENTIFICATION_COLLECTION}/{cid}"),
            cid,
            identifier,
            subject_cid: self.cid.clone(),
            name,
            // In the order they're made.
            date: format!("{day}T12:{:02}:00Z", self.identifications.len()),
            changed: vec![],
        });
    }

    /// Note on each identification what differs from `before`, the
    /// occurrence as it was.
    fn mark_changes(&mut self, before: &Self) {
        let place = |o: &Self| (o.latitude, o.longitude, o.uncertainty_meters);
        let changes = [
            ("eventDate", self.event_date != before.event_date),
            ("location", place(self) != place(before)),
            ("photos", self.images != before.images),
        ];
        for identification in &mut self.identifications {
            for (field, changed) in changes {
                if changed && !identification.changed.iter().any(|c| c == field) {
                    identification.changed.push(field.into());
                }
            }
        }
    }

    /// Its identifications as the appview serves them, newest first.
    fn identifications_json(&self) -> Vec<Value> {
        self.identifications
            .iter()
            .rev()
            .map(|i| {
                json!({
                    "uri": i.uri,
                    "cid": i.cid,
                    "did": i.identifier,
                    "subject_uri": self.uri,
                    "subject_cid": i.subject_cid,
                    "scientific_name": i.name.scientific_name,
                    "taxon_rank": i.name.rank,
                    "taxon_id": i.name.taxon_id,
                    "kingdom": i.name.kingdom,
                    "date_identified": i.date,
                    "identifier": profile(i.identifier),
                    "changedSinceId": i.changed,
                })
            })
            .collect()
    }
}

fn profile(did: &str) -> Value {
    let (handle, name) = match did {
        USER_DID => (USER_HANDLE, "Test Observer"),
        THIRD_DID => ("third.test", "Third Person"),
        _ => ("other.test", "Another Observer"),
    };
    json!({"did": did, "handle": handle, "displayName": name, "avatar": null})
}

/// The state to start from.
#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Seed {
    #[serde(default)]
    pub occurrences: Vec<SeedOccurrence>,
    /// Hold writes unindexed until `POST /fake/index`.
    #[serde(default)]
    pub hold_indexing: bool,
    /// Hold the answer to every request for a later page of Explore until
    /// `POST /fake/pages`, so a test can act while the page loads.
    #[serde(default)]
    pub hold_pages: bool,
    /// Save this many creates but answer them with a 504, as a proxy does
    /// when it gives up waiting, so a test can try one again.
    #[serde(default)]
    pub lose_answers: u32,
    /// The user's linked iNaturalist account, if any.
    #[serde(default)]
    pub inat: Option<SeedInat>,
}

/// A linked iNaturalist account and the preferences for posting to it.
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeedInat {
    pub login: String,
    /// Whether new observations are posted by default; unset is null.
    #[serde(default)]
    pub crosspost: Option<bool>,
    /// Whether that default needs photos; unset is null.
    #[serde(default)]
    pub require_photos: Option<bool>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeedOccurrence {
    /// The last part of its URI, `at://<did>/<collection>/<rkey>`.
    pub rkey: String,
    /// Observed by the signed-in user, rather than someone else.
    #[serde(default = "yes")]
    pub mine: bool,
    /// Its observer's identification, if any. Names in the fake's taxon list
    /// get their common name, rank, and kingdom.
    pub scientific_name: Option<String>,
    /// Any others, oldest first.
    #[serde(default)]
    pub identifications: Vec<SeedIdentification>,
    #[serde(default)]
    pub event_date: Option<String>,
    #[serde(default = "default_latitude")]
    pub latitude: f64,
    #[serde(default = "default_longitude")]
    pub longitude: f64,
    /// How far off its coordinates may be.
    #[serde(default)]
    pub uncertainty_meters: Option<i64>,
    #[serde(default)]
    pub remarks: Option<String>,
    /// How many photos it has.
    #[serde(default)]
    pub photos: u8,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeedIdentification {
    pub scientific_name: String,
    #[serde(default)]
    pub by: Identifier,
    /// What the observer has changed since, such as `eventDate`.
    #[serde(default)]
    pub changed_since: Vec<String>,
}

/// Who made a seeded identification.
#[derive(Deserialize, Debug, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
pub enum Identifier {
    /// The signed-in user.
    Me,
    /// Whoever observes the occurrences that aren't the user's.
    #[default]
    Other,
    Third,
}

impl Identifier {
    fn did(self) -> &'static str {
        match self {
            Self::Me => USER_DID,
            Self::Other => OTHER_DID,
            Self::Third => THIRD_DID,
        }
    }
}

fn yes() -> bool {
    true
}

fn default_latitude() -> f64 {
    37.8
}

fn default_longitude() -> f64 {
    -122.25
}

impl Seed {
    /// A few occurrences to look around with: one of the user's without an
    /// identification, one with, and someone else's.
    pub fn sample() -> Self {
        let occurrence = |rkey: &str, mine, name: Option<&str>, date: &str| SeedOccurrence {
            rkey: rkey.into(),
            mine,
            scientific_name: name.map(Into::into),
            identifications: vec![],
            event_date: Some(date.into()),
            latitude: default_latitude(),
            longitude: default_longitude(),
            uncertainty_meters: None,
            remarks: None,
            photos: 0,
        };
        Self {
            occurrences: vec![
                occurrence("unidentified", true, None, "2026-11-10"),
                occurrence("oak", true, Some("Quercus agrifolia"), "2026-11-09"),
                occurrence("squirrel", false, Some("Sciurus griseus"), "2026-11-08"),
            ],
            hold_indexing: false,
            hold_pages: false,
            inat: None,
            lose_answers: 0,
        }
    }
}

#[derive(Default)]
struct World {
    /// What reads return, newest first.
    indexed: Vec<Occurrence>,
    /// Writes saved but not yet indexed.
    held: Vec<Occurrence>,
    /// URIs of occurrences deleted but not yet dropped from the index.
    held_deletions: Vec<String>,
    hold_indexing: bool,
    revisions: u32,
    inat: Option<SeedInat>,
    /// URIs of the occurrences created with `crosspostToInaturalist`.
    crossposted: Vec<String>,
    /// How many more creates to answer with a 504.
    lose_answers: u32,
}

impl World {
    fn from_seed(seed: &Seed) -> Self {
        let mut world = Self {
            hold_indexing: seed.hold_indexing,
            inat: seed.inat.clone(),
            lose_answers: seed.lose_answers,
            ..Self::default()
        };
        for s in &seed.occurrences {
            let observer = if s.mine { USER_DID } else { OTHER_DID };
            let images = (0..s.photos).map(|_| world.next_cid()).collect();
            // The event's date may be a full timestamp.
            let day = s
                .event_date
                .as_deref()
                .and_then(|d| d.get(..10))
                .unwrap_or("2026-11-01");
            let mut occurrence = Occurrence {
                uri: format!("at://{observer}/{COLLECTION}/{}", s.rkey),
                cid: world.next_cid(),
                observer,
                identifications: vec![],
                created_at: format!("{day}T12:00:00Z"),
                event_date: s.event_date.clone(),
                latitude: s.latitude,
                longitude: s.longitude,
                uncertainty_meters: s.uncertainty_meters,
                remarks: s.remarks.clone(),
                images,
            };
            if let Some(name) = &s.scientific_name {
                occurrence.identify(world.next_cid(), observer, Name::known(name), day, true);
            }
            for i in &s.identifications {
                let name = Name::known(&i.scientific_name);
                occurrence.identify(world.next_cid(), i.by.did(), name, day, true);
                if let Some(made) = occurrence.identifications.last_mut() {
                    made.changed.clone_from(&i.changed_since);
                }
            }
            world.indexed.push(occurrence);
        }
        world
    }

    fn next_cid(&mut self) -> String {
        self.revisions += 1;
        format!("bafyfake{}", self.revisions)
    }

    /// The latest saved version, indexed or not, unless it was deleted.
    fn latest(&self, uri: &str) -> Option<&Occurrence> {
        if self.held_deletions.iter().any(|d| d == uri) {
            return None;
        }
        self.held
            .iter()
            .find(|o| o.uri == uri)
            .or_else(|| self.indexed.iter().find(|o| o.uri == uri))
    }

    /// The latest saved version of the occurrence with the identification at
    /// `uri`.
    fn identified(&self, uri: &str) -> Option<&Occurrence> {
        self.held
            .iter()
            .chain(&self.indexed)
            .find(|o| o.identifications.iter().any(|i| i.uri == uri))
            .and_then(|o| self.latest(&o.uri))
    }

    fn save(&mut self, occurrence: Occurrence) {
        if self.hold_indexing {
            self.held.retain(|o| o.uri != occurrence.uri);
            self.held.push(occurrence);
        } else {
            self.index(occurrence);
        }
    }

    fn delete(&mut self, uri: &str) {
        self.held.retain(|o| o.uri != uri);
        if self.hold_indexing {
            self.held_deletions.push(uri.to_string());
        } else {
            self.indexed.retain(|o| o.uri != uri);
        }
    }

    fn index(&mut self, occurrence: Occurrence) {
        match self.indexed.iter_mut().find(|o| o.uri == occurrence.uri) {
            Some(shown) => *shown = occurrence,
            None => self.indexed.insert(0, occurrence),
        }
    }
}

struct Fake {
    world: Mutex<World>,
    contract: Contract,
    /// Whether later pages of Explore are answered; false while held.
    pages: watch::Sender<bool>,
}

type Shared = State<Arc<Fake>>;

pub fn router(seed: Seed) -> Router {
    let fake = Arc::new(Fake {
        world: Mutex::new(World::from_seed(&seed)),
        contract: Contract::bundled(),
        pages: watch::Sender::new(!seed.hold_pages),
    });
    Router::new()
        .route("/oauth/me", get(me))
        .route("/api/feeds/explore", get(explore))
        .route("/api/profiles/{did}/feed", get(profile_feed))
        .route("/api/occurrences/bbox", get(bbox))
        .route("/api/taxa/search", get(taxa_search))
        .route("/api/inat/account", get(inat_account))
        .route("/api/user/preferences", get(preferences))
        .route("/api/occurrences", post(create).put(update))
        .route("/api/occurrences/{uri}", get(detail).delete(remove))
        .route("/api/identifications", post(identify))
        .route("/api/identifications/{uri}", delete(withdraw))
        .route("/api/species-id", post(species_id))
        .route("/media/blob/{did}/{cid}", get(photo))
        .route("/media/thumb/{did}/{cid}", get(photo))
        .route("/fake/reset", post(reset))
        .route("/fake/index", post(index))
        .route("/fake/pages", post(release_pages))
        .route("/fake/state", get(state))
        // Photos arrive base64-encoded in the JSON body.
        .layer(DefaultBodyLimit::max(64 << 20))
        .layer(middleware::from_fn(log))
        .with_state(fake)
}

async fn log(request: Request, next: Next) -> Response {
    let line = format!("{} {}", request.method(), request.uri());
    let response = next.run(request).await;
    eprintln!("{line} -> {}", response.status().as_u16());
    response
}

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    let message = message.into();
    eprintln!("  {message}");
    (status, Json(json!({"error": message}))).into_response()
}

/// Where the app reached the fake, for the photo URLs it serves.
fn origin(headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost");
    format!("http://{host}")
}

fn signed_in(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("Bearer ") && v.len() > "Bearer ".len())
}

async fn me(headers: HeaderMap) -> Json<Value> {
    let user = signed_in(&headers).then(|| profile(USER_DID));
    Json(json!({ "user": user }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExploreQuery {
    taxon: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    observer: Option<String>,
    limit: Option<usize>,
    /// Where the page starts: how many results come before it.
    cursor: Option<String>,
}

async fn explore(
    State(fake): Shared,
    headers: HeaderMap,
    Query(query): Query<ExploreQuery>,
) -> Json<Value> {
    let origin = origin(&headers);
    let offset: usize = query
        .cursor
        .as_deref()
        .map_or(0, |c| c.parse().unwrap_or(0));
    if offset > 0 {
        // Fails only if the sender is gone, which it can't be while serving.
        let _ = fake.pages.subscribe().wait_for(|answered| *answered).await;
    }
    let limit = query.limit.unwrap_or(30);
    let world = fake.world.lock().unwrap();
    let taxon = query.taxon.as_deref().map(str::to_lowercase);
    let occurrences: Vec<Value> = world
        .indexed
        .iter()
        .filter(|o| {
            query
                .observer
                .as_deref()
                .is_none_or(|did| o.observer == did)
        })
        .filter(|o| {
            taxon
                .as_deref()
                .is_none_or(|t| o.scientific_name().to_lowercase().starts_with(t))
        })
        .filter(|o| {
            let day = o.event_date.as_deref().map(|d| d.get(..10).unwrap_or(d));
            let dated = query.start_date.is_none() && query.end_date.is_none();
            dated
                || day.is_some_and(|day| {
                    query.start_date.as_deref().is_none_or(|s| day >= s)
                        && query.end_date.as_deref().is_none_or(|e| day <= e)
                })
        })
        .map(|o| o.to_json(&origin))
        .collect();
    let next = offset + limit;
    let cursor = (occurrences.len() > next).then(|| next.to_string());
    let occurrences: Vec<Value> = occurrences.into_iter().skip(offset).take(limit).collect();
    Json(json!({
        "occurrences": occurrences,
        "cursor": cursor,
        "meta": {"filters": {
            "taxon": query.taxon,
            "kingdom": null,
            "startDate": query.start_date,
            "endDate": query.end_date,
            "observer": query.observer,
        }},
    }))
}

async fn profile_feed(
    State(fake): Shared,
    headers: HeaderMap,
    Path(did): Path<String>,
) -> Json<Value> {
    let origin = origin(&headers);
    let world = fake.world.lock().unwrap();
    let theirs: Vec<&Occurrence> = world.indexed.iter().filter(|o| o.observer == did).collect();
    let mut species: Vec<&str> = theirs
        .iter()
        .map(|o| o.scientific_name())
        .filter(|n| !n.is_empty())
        .collect();
    species.sort_unstable();
    species.dedup();
    Json(json!({
        "profile": profile(&did),
        "counts": {
            "observations": theirs.len(),
            "identifications": world
                .indexed
                .iter()
                .flat_map(|o| &o.identifications)
                .filter(|i| i.identifier == did)
                .count(),
            "species": species.len(),
        },
        "occurrences": theirs.iter().map(|o| o.to_json(&origin)).collect::<Vec<_>>(),
        "identifications": [],
        "cursor": null,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BboxQuery {
    min_lat: f64,
    min_lng: f64,
    max_lat: f64,
    max_lng: f64,
}

async fn bbox(
    State(fake): Shared,
    headers: HeaderMap,
    Query(area): Query<BboxQuery>,
) -> Json<Value> {
    let origin = origin(&headers);
    let world = fake.world.lock().unwrap();
    let occurrences: Vec<Value> = world
        .indexed
        .iter()
        .filter(|o| {
            (area.min_lat..=area.max_lat).contains(&o.latitude)
                && (area.min_lng..=area.max_lng).contains(&o.longitude)
        })
        .map(|o| o.to_json(&origin))
        .collect();
    Json(json!({
        "meta": {
            "bounds": {
                "minLat": area.min_lat,
                "minLng": area.min_lng,
                "maxLat": area.max_lat,
                "maxLng": area.max_lng,
            },
            "count": occurrences.len(),
        },
        "occurrences": occurrences,
    }))
}

#[derive(Deserialize)]
struct TaxaQuery {
    q: String,
}

async fn taxa_search(Query(query): Query<TaxaQuery>) -> Json<Value> {
    let q = query.q.trim().to_lowercase();
    let results: Vec<Value> = TAXA
        .iter()
        .filter(|t| {
            q.len() >= 2
                && (t.scientific_name.to_lowercase().contains(&q)
                    || t.common_name.to_lowercase().contains(&q))
        })
        .map(Taxon::to_json)
        .collect();
    Json(json!({ "results": results }))
}

/// The body of a create or update, after checking it against the spec.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Write {
    uri: Option<String>,
    /// On a create, also post it to iNaturalist.
    crosspost_to_inaturalist: Option<bool>,
    /// On a create, the record key the client chose.
    rkey: Option<String>,
    latitude: f64,
    longitude: f64,
    coordinate_uncertainty_in_meters: Option<i64>,
    event_date: Option<String>,
    occurrence_remarks: Option<String>,
    scientific_name: Option<String>,
    taxon_rank: Option<String>,
    kingdom: Option<String>,
    taxon_id: Option<String>,
    /// On an update, the photos to keep; without it, all of them.
    retained_blob_cids: Option<Vec<String>>,
    /// On an update, the photos in their new order, which also says which
    /// to keep, in place of `retained_blob_cids`.
    photo_order: Option<Vec<PhotoOrderEntry>>,
}

/// One photo in an update's `photoOrder`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum PhotoOrderEntry {
    /// One the occurrence has, by blob CID.
    Retained(String),
    /// One of the update's `images`, which the fake doesn't keep.
    New(serde::de::IgnoredAny),
}

impl Write {
    /// What it identifies the occurrence as, if it names a taxon.
    fn name(&self) -> Option<Name> {
        let name = self.scientific_name.as_deref()?.trim();
        (!name.is_empty()).then(|| Name {
            scientific_name: name.to_string(),
            rank: self.taxon_rank.clone(),
            kingdom: self.kingdom.clone(),
            taxon_id: self.taxon_id.clone(),
        })
    }
}

/// Check the token and body of a write to `path`, as the appview would.
fn accept<T: DeserializeOwned>(
    fake: &Fake,
    method: &str,
    path: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<T, (StatusCode, String)> {
    if !signed_in(headers) {
        return Err((StatusCode::UNAUTHORIZED, "Not signed in".into()));
    }
    let value: Value = serde_json::from_slice(body)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Invalid JSON: {e}")))?;
    fake.contract
        .check_request(method, path, &value)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Request {e}")))?;
    serde_json::from_value(value).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
}

fn saved(occurrence: &Occurrence) -> Json<Value> {
    Json(json!({"success": true, "uri": occurrence.uri, "cid": occurrence.cid}))
}

async fn create(State(fake): Shared, headers: HeaderMap, body: Bytes) -> Response {
    let write: Write = match accept(&fake, "post", "/api/occurrences", &headers, &body) {
        Ok(write) => write,
        Err((status, message)) => return error(status, message),
    };
    let mut world = fake.world.lock().unwrap();
    let cid = world.next_cid();
    let rkey = write
        .rkey
        .clone()
        .unwrap_or_else(|| format!("created{}", world.revisions));
    let uri = format!("at://{USER_DID}/{COLLECTION}/{rkey}");
    // As at the appview, a create under a key already used is a retry of one
    // that got through, and applies to the occurrence there.
    let (created_at, images, identifications) = match world.latest(&uri) {
        Some(existing) => (
            existing.created_at.clone(),
            existing.images.clone(),
            existing.identifications.clone(),
        ),
        None => (format!("{TODAY}T12:00:00Z"), Vec::new(), Vec::new()),
    };
    let name = write.name();
    let mut occurrence = Occurrence {
        uri,
        cid,
        observer: USER_DID,
        identifications,
        created_at,
        event_date: write.event_date,
        latitude: write.latitude,
        longitude: write.longitude,
        uncertainty_meters: write.coordinate_uncertainty_in_meters,
        remarks: write.occurrence_remarks,
        images,
    };
    if let Some(name) = name {
        occurrence.identify(world.next_cid(), USER_DID, name, TODAY, false);
    }
    // As at the appview, queueing one already queued does nothing.
    if write.crosspost_to_inaturalist == Some(true) && !world.crossposted.contains(&occurrence.uri)
    {
        world.crossposted.push(occurrence.uri.clone());
    }
    let response = saved(&occurrence);
    world.save(occurrence);
    if world.lose_answers > 0 {
        world.lose_answers -= 1;
        return StatusCode::GATEWAY_TIMEOUT.into_response();
    }
    response.into_response()
}

async fn inat_account(State(fake): Shared) -> Json<Value> {
    let world = fake.world.lock().unwrap();
    let login = world.inat.as_ref().map(|i| i.login.clone());
    Json(json!({"enabled": true, "login": login, "linkedAt": null}))
}

async fn preferences(State(fake): Shared) -> Json<Value> {
    let world = fake.world.lock().unwrap();
    let inat = world.inat.as_ref();
    Json(json!({
        "defaultLicense": null,
        "basemap": null,
        "crosspostInaturalist": inat.and_then(|i| i.crosspost),
        "crosspostInaturalistRequirePhotos": inat.and_then(|i| i.require_photos),
    }))
}

async fn update(State(fake): Shared, headers: HeaderMap, body: Bytes) -> Response {
    let write: Write = match accept(&fake, "put", "/api/occurrences", &headers, &body) {
        Ok(write) => write,
        Err((status, message)) => return error(status, message),
    };
    let mut world = fake.world.lock().unwrap();
    let uri = write.uri.clone().unwrap_or_default();
    let Some(existing) = world.latest(&uri).cloned() else {
        return error(StatusCode::NOT_FOUND, "Occurrence not found");
    };
    if existing.observer != USER_DID {
        return error(
            StatusCode::FORBIDDEN,
            "Cannot edit another user's occurrence",
        );
    }
    let cid = world.next_cid();
    let name = write.name();
    let images = match (&write.photo_order, &write.retained_blob_cids) {
        (Some(order), _) => order
            .iter()
            .filter_map(|entry| match entry {
                PhotoOrderEntry::Retained(cid) => existing.images.iter().find(|i| *i == cid),
                PhotoOrderEntry::New(_) => None,
            })
            .cloned()
            .collect(),
        (None, Some(kept)) => existing
            .images
            .iter()
            .filter(|cid| kept.contains(cid))
            .cloned()
            .collect(),
        (None, None) => existing.images.clone(),
    };
    let mut occurrence = Occurrence {
        cid,
        event_date: write.event_date,
        latitude: write.latitude,
        longitude: write.longitude,
        uncertainty_meters: write.coordinate_uncertainty_in_meters,
        remarks: write.occurrence_remarks,
        images,
        ..existing.clone()
    };
    occurrence.mark_changes(&existing);
    // Without a name the update adds no identification, so the ones the
    // occurrence has stand.
    if let Some(name) = name {
        occurrence.identify(world.next_cid(), USER_DID, name, TODAY, false);
    }
    let response = saved(&occurrence);
    world.save(occurrence);
    response.into_response()
}

async fn remove(State(fake): Shared, headers: HeaderMap, Path(uri): Path<String>) -> Response {
    if !signed_in(&headers) {
        return error(StatusCode::UNAUTHORIZED, "Not signed in");
    }
    let mut world = fake.world.lock().unwrap();
    let Some(existing) = world.latest(&uri) else {
        return error(StatusCode::NOT_FOUND, "Occurrence not found");
    };
    if existing.observer != USER_DID {
        return error(
            StatusCode::FORBIDDEN,
            "Cannot delete another user's occurrence",
        );
    }
    world.delete(&uri);
    Json(json!({"success": true})).into_response()
}

async fn detail(State(fake): Shared, headers: HeaderMap, Path(uri): Path<String>) -> Response {
    let world = fake.world.lock().unwrap();
    let Some(occurrence) = world.indexed.iter().find(|o| o.uri == uri) else {
        return error(StatusCode::NOT_FOUND, "Occurrence not found");
    };
    Json(json!({
        "occurrence": occurrence.to_json(&origin(&headers)),
        "identifications": occurrence.identifications_json(),
        "comments": [],
    }))
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewIdentification {
    occurrence_uri: String,
    scientific_name: String,
    taxon_rank: Option<String>,
    kingdom: Option<String>,
    taxon_id: Option<String>,
}

async fn identify(State(fake): Shared, headers: HeaderMap, body: Bytes) -> Response {
    let path = "/api/identifications";
    let new: NewIdentification = match accept(&fake, "post", path, &headers, &body) {
        Ok(new) => new,
        Err((status, message)) => return error(status, message),
    };
    let mut world = fake.world.lock().unwrap();
    let Some(mut occurrence) = world.latest(&new.occurrence_uri).cloned() else {
        return error(StatusCode::NOT_FOUND, "Occurrence not found");
    };
    let name = Name {
        scientific_name: new.scientific_name,
        rank: new.taxon_rank,
        kingdom: new.kingdom,
        taxon_id: new.taxon_id,
    };
    occurrence.identify(world.next_cid(), USER_DID, name, TODAY, true);
    let made = occurrence.identifications.last();
    let answer = json!({
        "success": true,
        "uri": made.map(|i| &i.uri),
        "cid": made.map(|i| &i.cid),
    });
    world.save(occurrence);
    Json(answer).into_response()
}

async fn withdraw(State(fake): Shared, headers: HeaderMap, Path(uri): Path<String>) -> Response {
    if !signed_in(&headers) {
        return error(StatusCode::UNAUTHORIZED, "Not signed in");
    }
    if !uri.starts_with(&format!("at://{USER_DID}/")) {
        return error(
            StatusCode::FORBIDDEN,
            "Cannot delete another user's identification",
        );
    }
    let mut world = fake.world.lock().unwrap();
    let Some(mut occurrence) = world.identified(&uri).cloned() else {
        return error(StatusCode::NOT_FOUND, "Identification not found");
    };
    occurrence.identifications.retain(|i| i.uri != uri);
    world.save(occurrence);
    Json(json!({"success": true})).into_response()
}

#[derive(Deserialize)]
struct PhotoToIdentify {
    image: String,
}

/// Sees an oak in any photo: surely one of the genus, and probably a coast
/// live oak.
async fn species_id(State(fake): Shared, headers: HeaderMap, body: Bytes) -> Response {
    let path = "/api/species-id";
    let photo: PhotoToIdentify = match accept(&fake, "post", path, &headers, &body) {
        Ok(photo) => photo,
        Err((status, message)) => return error(status, message),
    };
    // How a JPEG starts, in base64.
    if !photo.image.starts_with("/9j/") {
        return error(StatusCode::BAD_REQUEST, "The image isn't a JPEG");
    }
    let suggestion = |name: &str, confidence: f64, in_range: bool| {
        let known = taxon(name);
        json!({
            "scientificName": name,
            "confidence": confidence,
            "commonName": known.map(|t| t.common_name),
            "kingdom": known.map(|t| t.kingdom),
            "inRange": in_range,
            "taxonMatch": known.map(Taxon::to_json),
        })
    };
    Json(json!({
        "suggestions": [
            suggestion("Quercus agrifolia", 0.91, true),
            suggestion("Quercus lobata", 0.64, false),
        ],
        "fallback": {
            "rank": "genus",
            "scientificName": "Quercus",
            "confidence": 0.62,
            "commonName": "Oaks",
            "kingdom": "Plantae",
            "taxonMatch": taxon("Quercus").map(Taxon::to_json),
        },
        "modelVersion": "fake",
        "inferenceTimeMs": 1,
    }))
    .into_response()
}

/// Every photo, and every thumbnail of one, is the same picture.
async fn photo(Path((_did, _cid)): Path<(String, String)>) -> Response {
    let png: &[u8] = include_bytes!("photo.png");
    ([(header::CONTENT_TYPE, "image/png")], png).into_response()
}

async fn reset(State(fake): Shared, body: Bytes) -> Response {
    let seed = if body.iter().all(u8::is_ascii_whitespace) {
        Seed::sample()
    } else {
        match serde_json::from_slice(&body) {
            Ok(seed) => seed,
            Err(e) => return error(StatusCode::BAD_REQUEST, format!("Invalid seed: {e}")),
        }
    };
    *fake.world.lock().unwrap() = World::from_seed(&seed);
    fake.pages.send_replace(!seed.hold_pages);
    StatusCode::NO_CONTENT.into_response()
}

async fn release_pages(State(fake): Shared) -> StatusCode {
    fake.pages.send_replace(true);
    StatusCode::NO_CONTENT
}

async fn index(State(fake): Shared) -> StatusCode {
    let mut world = fake.world.lock().unwrap();
    for occurrence in std::mem::take(&mut world.held) {
        world.index(occurrence);
    }
    for uri in std::mem::take(&mut world.held_deletions) {
        world.indexed.retain(|o| o.uri != uri);
    }
    StatusCode::NO_CONTENT
}

async fn state(State(fake): Shared, headers: HeaderMap) -> Json<Value> {
    let origin = origin(&headers);
    let world = fake.world.lock().unwrap();
    let json =
        |list: &[Occurrence]| -> Vec<Value> { list.iter().map(|o| o.to_json(&origin)).collect() };
    Json(json!({
        "holdIndexing": world.hold_indexing,
        "indexed": json(&world.indexed),
        "held": json(&world.held),
        "heldDeletions": world.held_deletions,
        "crossposted": world.crossposted,
    }))
}

#[cfg(test)]
mod tests;
