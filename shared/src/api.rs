//! The observ.ing REST API: response shapes, URLs, and request bodies.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::model::{Bbox, Draft, ExternalRecord, Filters, Photo, RemoteImage, TaxonPick, User};

pub const DEFAULT_BASE_URL: &str = "https://observ.ing";
pub const PAGE_SIZE: u32 = 30;
/// Occurrences requested for a map area.
pub const BBOX_LIMIT: u32 = 500;

#[derive(Deserialize, Debug)]
pub struct MeResponse {
    pub user: Option<User>,
}

/// The answer to `GET /api/inat/account`.
#[derive(Deserialize, Debug)]
pub struct InatAccount {
    /// Whether the server posts to iNaturalist at all.
    pub enabled: bool,
    /// The linked account's login, if one is linked.
    #[serde(default)]
    pub login: Option<String>,
}

/// The parts of `GET /api/user/preferences` this app uses. Unset ones are
/// null.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    #[serde(default)]
    pub crosspost_inaturalist: Option<bool>,
    #[serde(default)]
    pub crosspost_inaturalist_require_photos: Option<bool>,
}

/// The parts of `GET /api/occurrences/{uri}` this app uses.
#[derive(Deserialize, Debug)]
pub struct OccurrenceDetail {
    pub occurrence: Occurrence,
    /// Newest first.
    pub identifications: Vec<Identification>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Identification {
    pub uri: String,
    pub scientific_name: String,
    #[serde(default)]
    pub taxon_rank: Option<String>,
    #[serde(default)]
    pub kingdom: Option<String>,
    #[serde(default)]
    pub taxon_id: Option<String>,
    /// `None` only for one this app has posted and the server hasn't listed.
    #[serde(default)]
    pub date_identified: Option<String>,
    pub identifier: Observer,
    /// What the observer has changed on the occurrence since, as field
    /// names such as `eventDate`. `None` when the server can't tell.
    #[serde(default, rename = "changedSinceId")]
    pub changed_since_id: Option<Vec<String>>,
}

/// The parts of the answer to `POST /api/species-id` this app uses.
#[derive(Deserialize, Debug)]
pub struct SpeciesId {
    pub suggestions: Vec<SpeciesSuggestion>,
    /// A broader taxon, when no species is likely enough but it is.
    #[serde(default)]
    pub fallback: Option<RankFallback>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SpeciesSuggestion {
    pub scientific_name: String,
    /// How alike the photo and the species are, from 0 to 1.
    pub confidence: f64,
    #[serde(default)]
    pub common_name: Option<String>,
    #[serde(default)]
    pub kingdom: Option<String>,
    /// Whether it is known from where the photo was taken; `None` if unknown.
    #[serde(default)]
    pub in_range: Option<bool>,
    /// The taxon search's record of it, if it has one.
    #[serde(default)]
    pub taxon_match: Option<TaxonPick>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RankFallback {
    pub rank: String,
    pub scientific_name: String,
    /// How likely the photo is of something in it, from 0 to 1.
    pub confidence: f64,
    #[serde(default)]
    pub common_name: Option<String>,
    #[serde(default)]
    pub kingdom: Option<String>,
    #[serde(default)]
    pub taxon_match: Option<TaxonPick>,
}

/// The answer to creating or updating a record.
#[derive(Deserialize, Debug)]
pub struct SavedRecord {
    pub cid: String,
    #[serde(default)]
    pub uri: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct OccurrenceList {
    pub occurrences: Vec<Occurrence>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct TaxaResponse {
    pub results: Vec<TaxonPick>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub uri: String,
    /// The revision, which changes with every edit.
    #[serde(default)]
    pub cid: Option<String>,
    pub observer: Observer,
    #[serde(default)]
    pub community_id: Option<String>,
    #[serde(default)]
    pub effective_taxonomy: Option<Taxonomy>,
    #[serde(default)]
    pub event_date: Option<String>,
    #[serde(default)]
    pub location: Option<Location>,
    #[serde(default)]
    pub organism_quantity: Option<String>,
    #[serde(default)]
    pub organism_quantity_type: Option<String>,
    #[serde(default)]
    pub occurrence_remarks: Option<String>,
    #[serde(default)]
    pub event_remarks: Option<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub external_records: Vec<ExternalRecord>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Observer {
    pub did: String,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

impl Observer {
    /// The display name, else the handle, else the DID.
    pub fn name(&self) -> &str {
        // The appview sends "" for an account with no display name.
        [&self.display_name, &self.handle]
            .into_iter()
            .flatten()
            .find(|name| !name.trim().is_empty())
            .unwrap_or(&self.did)
    }
}

impl From<&User> for Observer {
    fn from(user: &User) -> Self {
        Self {
            did: user.did.clone(),
            handle: Some(user.handle.clone()),
            display_name: user.display_name.clone(),
            avatar: user.avatar.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Taxonomy {
    pub scientific_name: String,
    #[serde(default)]
    pub taxon_id: Option<String>,
    #[serde(default)]
    pub vernacular_name: Option<String>,
    #[serde(default)]
    pub rank: Option<String>,
    #[serde(default)]
    pub kingdom: Option<String>,
}

impl Taxonomy {
    pub fn taxon(&self) -> TaxonPick {
        TaxonPick {
            scientific_name: self.scientific_name.clone(),
            common_name: self.vernacular_name.clone(),
            rank: self.rank.clone().unwrap_or_default(),
            kingdom: self.kingdom.clone(),
            taxon_id: self.taxon_id.clone(),
            photo_url: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default)]
    pub uncertainty_meters: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Image {
    pub url: String,
}

impl Image {
    /// The blob CID, which is the last segment of `/media/blob/{did}/{cid}`.
    pub fn cid(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or_default()
    }
}

impl Occurrence {
    /// The day of the event, `YYYY-MM-DD`, if the occurrence is dated.
    fn event_day(&self) -> Option<&str> {
        self.event_date.as_deref().and_then(|d| d.get(..10))
    }

    /// Whether this occurrence passes `filters`. The bounding-box endpoint
    /// takes no taxon or date parameters, so map-area results are filtered
    /// here the way `/api/feeds/explore` filters on the server: scientific
    /// name prefix (case-insensitive), and undated occurrences never match a
    /// date filter. `observer`, a DID, keeps only that user's occurrences.
    pub fn matches(&self, filters: &Filters, observer: Option<&str>) -> bool {
        if observer.is_some_and(|did| did != self.observer.did) {
            return false;
        }
        if let Some(taxon) = filters.taxon.as_deref().filter(|t| !t.is_empty()) {
            let name = self
                .effective_taxonomy
                .as_ref()
                .map(|t| t.scientific_name.as_str())
                .or(self.community_id.as_deref())
                .unwrap_or_default();
            if !name.to_lowercase().starts_with(&taxon.to_lowercase()) {
                return false;
            }
        }
        if filters.start_date.is_some() || filters.end_date.is_some() {
            let Some(day) = self.event_day() else {
                return false;
            };
            if filters.start_date.as_deref().is_some_and(|s| day < s)
                || filters.end_date.as_deref().is_some_and(|e| day > e)
            {
                return false;
            }
        }
        true
    }

    /// Its photos, as a draft of it holds them.
    pub fn photos(&self) -> impl Iterator<Item = Photo> {
        self.images.iter().map(|i| {
            Photo::Remote(RemoteImage {
                cid: i.cid().to_string(),
                url: i.url.clone(),
            })
        })
    }

    pub fn to_draft(&self, id: String) -> Draft {
        Draft {
            id,
            remote_uri: Some(self.uri.clone()),
            rkey: None,
            photos: self.photos().collect(),
            latitude: self.location.as_ref().map(|l| l.latitude),
            longitude: self.location.as_ref().map(|l| l.longitude),
            uncertainty_meters: self.location.as_ref().and_then(|l| l.uncertainty_meters),
            event_date: self.event_date.clone(),
            remarks: self.occurrence_remarks.clone().unwrap_or_default(),
            taxon: self.effective_taxonomy.as_ref().map(Taxonomy::taxon),
            status: crate::model::DraftStatus::Editing,
            deleting: false,
            passthrough: crate::model::Passthrough {
                organism_quantity: self.organism_quantity.clone(),
                organism_quantity_type: self.organism_quantity_type.clone(),
                event_remarks: self.event_remarks.clone(),
                external_records: self.external_records.clone(),
            },
            saved: None,
            crosspost: None,
        }
    }

    /// This occurrence as it will be once the server has indexed `draft`,
    /// an edit of it saved as revision `cid`, with the photos it keeps in
    /// the edit's order. Photos added in the edit are left out, since the
    /// draft only has them as local files.
    pub fn with_edit(&self, draft: &Draft, cid: String) -> Self {
        let remarks = draft.remarks.trim();
        Self {
            cid: Some(cid),
            // Clearing the taxon sends no name, which leaves the server's
            // identifications as they were.
            effective_taxonomy: draft
                .taxon
                .as_ref()
                .map(|t| Taxonomy {
                    scientific_name: t.scientific_name.clone(),
                    taxon_id: t.taxon_id.clone(),
                    vernacular_name: t.common_name.clone(),
                    rank: (!t.rank.is_empty()).then(|| t.rank.clone()),
                    kingdom: t.kingdom.clone(),
                })
                .or_else(|| self.effective_taxonomy.clone()),
            event_date: draft.event_date.clone(),
            location: draft
                .latitude
                .zip(draft.longitude)
                .map(|(latitude, longitude)| Location {
                    latitude,
                    longitude,
                    uncertainty_meters: draft.uncertainty_meters,
                }),
            occurrence_remarks: (!remarks.is_empty()).then(|| remarks.to_string()),
            images: draft
                .photos
                .iter()
                .filter_map(|photo| match photo {
                    Photo::Remote(kept) => self.images.iter().find(|i| i.cid() == kept.cid),
                    Photo::Local(_) => None,
                })
                .cloned()
                .collect(),
            ..self.clone()
        }
    }

    /// A new occurrence as it will be once the server has indexed `draft`,
    /// which it saved at `uri` as revision `cid`. Like [`Self::with_edit`],
    /// it leaves out the photos, which the draft only has as local files.
    pub fn uploaded(draft: &Draft, uri: String, cid: String, observer: &User) -> Self {
        let blank = Self {
            uri,
            cid: None,
            observer: observer.into(),
            community_id: None,
            effective_taxonomy: None,
            event_date: None,
            location: None,
            organism_quantity: None,
            organism_quantity_type: None,
            occurrence_remarks: None,
            event_remarks: None,
            images: vec![],
            external_records: vec![],
            // Set by the server when it indexes the record; nothing here
            // reads it.
            created_at: String::new(),
        };
        blank.with_edit(draft, cid)
    }

    /// Whether this occurrence lies in `area`.
    pub fn is_in(&self, area: &Bbox) -> bool {
        self.location.as_ref().is_some_and(|l| {
            (area.min_lat..=area.max_lat).contains(&l.latitude)
                && (area.min_lng..=area.max_lng).contains(&l.longitude)
        })
    }

    /// Whether the server has indexed `edit`, made by [`Self::with_edit`].
    /// The identification an edit adds is indexed after the occurrence's new
    /// revision, so until then the server's copy can still lack a taxon.
    pub fn has_indexed(&self, edit: &Self) -> bool {
        self.cid == edit.cid
            && (edit.effective_taxonomy.is_none() || self.effective_taxonomy.is_some())
    }
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// `observer`, a DID, limits the feed to that user's occurrences.
pub fn explore_url(
    base: &str,
    filters: &Filters,
    observer: Option<&str>,
    cursor: Option<&str>,
) -> String {
    let mut url = format!("{base}/api/feeds/explore?limit={PAGE_SIZE}");
    let params = [
        ("taxon", filters.taxon.as_deref()),
        ("startDate", filters.start_date.as_deref()),
        ("endDate", filters.end_date.as_deref()),
        ("observer", observer),
        ("cursor", cursor),
    ];
    for (name, value) in params {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&{name}={}", encode(value)));
        }
    }
    url
}

pub fn bbox_url(base: &str, area: &Bbox) -> String {
    format!(
        "{base}/api/occurrences/bbox?minLat={}&minLng={}&maxLat={}&maxLng={}&limit={BBOX_LIMIT}",
        area.min_lat, area.min_lng, area.max_lat, area.max_lng
    )
}

pub fn taxa_url(base: &str, query: &str) -> String {
    format!("{base}/api/taxa/search?q={}", encode(query))
}

/// Where an occurrence and its identifications are read, and where it is
/// deleted.
pub fn occurrence_url(base: &str, uri: &str) -> String {
    format!("{base}/api/occurrences/{}", encode(uri))
}

/// Where an identification is deleted.
pub fn identification_url(base: &str, uri: &str) -> String {
    format!("{base}/api/identifications/{}", encode(uri))
}

/// The JSON body for identifying revision `cid` of the occurrence at `uri`.
pub fn identification_body(uri: &str, cid: &str, taxon: &TaxonPick) -> Value {
    let mut body = json!({
        "occurrenceUri": uri,
        "occurrenceCid": cid,
        "scientificName": taxon.scientific_name,
    });
    let rank = Some(&taxon.rank).filter(|r| !r.is_empty());
    for (key, value) in [
        ("taxonRank", rank),
        ("kingdom", taxon.kingdom.as_ref()),
        ("taxonId", taxon.taxon_id.as_ref()),
    ] {
        if let Some(value) = value {
            body[key] = json!(value);
        }
    }
    body
}

pub fn profile_feed_url(base: &str, did: &str) -> String {
    format!("{base}/api/profiles/{}/feed?limit={PAGE_SIZE}", encode(did))
}

/// The JSON body for creating (`POST`) or updating (`PUT`) an occurrence,
/// without the `images` array, which the shell adds from the photo files,
/// and asking for it to be posted to iNaturalist or not if `crosspost`.
/// `None` when the draft has no coordinates.
pub fn occurrence_body(draft: &Draft, crosspost: Option<bool>) -> Option<String> {
    let mut body = Map::new();
    body.insert("latitude".into(), json!(draft.latitude?));
    body.insert("longitude".into(), json!(draft.longitude?));
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            body.insert(key.into(), value);
        }
    };
    put("uri", draft.remote_uri.as_ref().map(|u| json!(u)));
    put("crosspostToInaturalist", crosspost.map(|c| json!(c)));
    // A create whose key the server already has is applied to the
    // occurrence there rather than making another.
    put("rkey", draft.rkey.as_ref().map(|k| json!(k)));
    put(
        "coordinateUncertaintyInMeters",
        draft.uncertainty_meters.map(|u| json!(u)),
    );
    put("eventDate", draft.event_date.as_ref().map(|d| json!(d)));
    let remarks = draft.remarks.trim();
    put(
        "occurrenceRemarks",
        (!remarks.is_empty()).then(|| json!(remarks)),
    );
    if let Some(taxon) = &draft.taxon {
        put("scientificName", Some(json!(taxon.scientific_name)));
        put(
            "taxonRank",
            (!taxon.rank.is_empty()).then(|| json!(taxon.rank)),
        );
        put("kingdom", taxon.kingdom.as_ref().map(|k| json!(k)));
        put("taxonId", taxon.taxon_id.as_ref().map(|t| json!(t)));
    }
    let pass = &draft.passthrough;
    put(
        "organismQuantity",
        pass.organism_quantity.as_ref().map(|q| json!(q)),
    );
    put(
        "organismQuantityType",
        pass.organism_quantity_type.as_ref().map(|q| json!(q)),
    );
    put(
        "eventRemarks",
        pass.event_remarks.as_ref().map(|r| json!(r)),
    );
    if draft.remote_uri.is_some() {
        put("externalRecords", Some(json!(pass.external_records)));
        // Every photo the edit keeps, in its order: the server's by blob
        // CID, which leaves out those removed, and those from the device by
        // their place among the photos sent, which are sent in their order.
        let mut sent = 0..;
        let order: Vec<Value> = draft
            .photos
            .iter()
            .map(|photo| match photo {
                Photo::Remote(image) => json!({"retained": image.cid}),
                Photo::Local(_) => json!({"new": sent.next()}),
            })
            .collect();
        put("photoOrder", Some(json!(order)));
    }
    Some(Value::Object(body).to_string())
}
