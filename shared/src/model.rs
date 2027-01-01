//! Domain types held in the core's model and persisted through the key-value store.

use facet::Facet;
use serde::{Deserialize, Serialize};

/// The signed-in user, as returned by `/oauth/me`.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub did: String,
    pub handle: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

/// A taxon chosen from the online taxon search.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaxonPick {
    pub scientific_name: String,
    #[serde(default)]
    pub common_name: Option<String>,
    pub rank: String,
    #[serde(default)]
    pub kingdom: Option<String>,
    #[serde(default)]
    pub taxon_id: Option<String>,
    /// A representative photo of the taxon, from the search.
    #[serde(default)]
    pub photo_url: Option<String>,
}

impl TaxonPick {
    /// With its photo at a URL the shells can load. Photos from Wikidata
    /// link to Commons over http, which neither platform will load; Commons
    /// serves https too.
    pub fn with_loadable_photo(mut self) -> Self {
        self.photo_url =
            self.photo_url.map(
                |url| match url.strip_prefix("http://commons.wikimedia.org/") {
                    Some(path) => format!("https://commons.wikimedia.org/{path}"),
                    None => url,
                },
            );
        self
    }
}

/// A photo the shell has saved into its own storage, with whatever metadata
/// it could read from the file.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NewPhoto {
    /// Path of the shell's copy of the photo, relative to its photo directory.
    pub path: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// How far off the position may be, from the photo's GPS metadata.
    pub accuracy_meters: Option<i32>,
    /// ISO 8601 capture time from the photo's metadata.
    pub taken_at: Option<String>,
}

/// A photo already uploaded with an occurrence that is being edited.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RemoteImage {
    pub cid: String,
    pub url: String,
}

/// One of a draft's photos, which it holds in the order they will have.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum Photo {
    /// A photo the shell has saved, by its path in the shell's photo
    /// directory, to be uploaded with the draft.
    Local(String),
    /// A photo the server already has, on the occurrence being edited.
    Remote(RemoteImage),
}

impl Photo {
    /// The path of a photo on the device.
    pub fn path(&self) -> Option<&String> {
        match self {
            Self::Local(path) => Some(path),
            Self::Remote(_) => None,
        }
    }

    /// Whether this and `other` are the same photo: the same file, or the
    /// same blob on the server, whatever URL it was given.
    pub fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Local(a), Self::Local(b)) => a == b,
            (Self::Remote(a), Self::Remote(b)) => a.cid == b.cid,
            _ => false,
        }
    }
}

/// The paths of the photos on the device among `photos`, in their order.
pub fn local_paths(photos: &[Photo]) -> impl Iterator<Item = &String> {
    photos.iter().filter_map(Photo::path)
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum DraftStatus {
    /// Still being edited; not sent.
    Editing,
    /// Waiting to be uploaded when the device is online and signed in.
    Queued,
    Uploading,
    /// The server rejected it. Editing and submitting again requeues it.
    Failed(String),
}

/// An occurrence that exists on this device and has not reached the server:
/// either a new one, or an edit of an existing one (`remote_uri` is set).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Draft {
    pub id: String,
    pub remote_uri: Option<String>,
    /// The record key a new occurrence is created under, chosen once so that
    /// trying its upload again, after an answer that never came, can't
    /// create it twice. `None` for an edit, and for a draft saved before
    /// drafts had one.
    #[serde(default)]
    pub rkey: Option<String>,
    pub photos: Vec<Photo>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub uncertainty_meters: Option<i32>,
    pub event_date: Option<String>,
    pub remarks: String,
    pub taxon: Option<TaxonPick>,
    pub status: DraftStatus,
    /// Not an edit but the deletion of the occurrence at `remote_uri`, which
    /// waits in the queue like an upload. Its fields are kept only to show
    /// which occurrence it is.
    #[serde(default)]
    pub deleting: bool,
    /// Fields this app does not edit. The update endpoint clears whatever is
    /// omitted, so an edit has to send them back unchanged.
    #[serde(default)]
    pub passthrough: Passthrough,
    /// The draft as of its last Save or Upload, which discarding changes
    /// goes back to. `None` until then, when discarding drops the draft.
    #[serde(default)]
    pub saved: Option<Checkpoint>,
    /// Whether the user chose to also post a new occurrence to iNaturalist.
    /// `None` follows their preference as it is when the draft is sent.
    #[serde(default)]
    pub crosspost: Option<bool>,
}

/// The fields of a draft that editing changes, as they were at a save.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub photos: Vec<Photo>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub uncertainty_meters: Option<i32>,
    pub event_date: Option<String>,
    pub remarks: String,
    pub taxon: Option<TaxonPick>,
    #[serde(default)]
    pub crosspost: Option<bool>,
    /// The draft's status before the changes since, which editing sets to
    /// `Editing`: queued, or rejected with the server's reason.
    pub status: DraftStatus,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Passthrough {
    pub organism_quantity: Option<String>,
    pub organism_quantity_type: Option<String>,
    pub event_remarks: Option<String>,
    pub external_records: Vec<ExternalRecord>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ExternalRecord {
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
}

impl Draft {
    /// The server requires coordinates, so a draft without them stays local.
    pub fn can_submit(&self) -> bool {
        self.latitude.is_some() && self.longitude.is_some()
    }

    /// Neither mid-upload nor a deletion, so its fields can change.
    pub fn is_editable(&self) -> bool {
        self.status != DraftStatus::Uploading && !self.deleting
    }

    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            photos: self.photos.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            uncertainty_meters: self.uncertainty_meters,
            event_date: self.event_date.clone(),
            remarks: self.remarks.clone(),
            taxon: self.taxon.clone(),
            crosspost: self.crosspost,
            status: self.status.clone(),
        }
    }

    /// Whether the fields differ from the last save, or `None` if the
    /// draft has never been saved.
    pub fn changed_since_save(&self) -> Option<bool> {
        let saved = self.saved.as_ref()?;
        let now = Checkpoint {
            status: saved.status.clone(),
            ..self.checkpoint()
        };
        Some(now != *saved)
    }

    /// Go back to the last save. Returns the photos only the discarded
    /// changes held, whose files can go.
    pub fn restore(&mut self, saved: Checkpoint) -> Vec<String> {
        let added = local_paths(&self.photos)
            .filter(|p| !local_paths(&saved.photos).any(|s| s == *p))
            .cloned()
            .collect();
        self.photos = saved.photos.clone();
        self.latitude = saved.latitude;
        self.longitude = saved.longitude;
        self.uncertainty_meters = saved.uncertainty_meters;
        self.event_date = saved.event_date.clone();
        self.remarks = saved.remarks.clone();
        self.taxon = saved.taxon.clone();
        self.crosspost = saved.crosspost;
        self.status = saved.status.clone();
        self.saved = Some(saved);
        added
    }

    /// The draft as of its last save, if it has been saved.
    pub fn as_saved(&self) -> Option<Self> {
        let saved = self.saved.clone()?;
        let mut draft = self.clone();
        draft.restore(saved);
        Some(draft)
    }

    /// Record the draft as it is now as its last save. Returns the photos
    /// removed since the previous save, whose files can now go.
    pub fn save(&mut self) -> Vec<String> {
        let removed = self.photos_removed_since_save();
        self.saved = Some(self.checkpoint());
        removed
    }

    /// The paths of its photos on the device, in their order, which is how
    /// they are uploaded.
    pub fn local_photos(&self) -> Vec<String> {
        local_paths(&self.photos).cloned().collect()
    }

    /// Every photo on the device the draft holds now or held at its last
    /// save, whose files go when the draft does.
    pub fn all_photos(&self) -> Vec<String> {
        let mut photos = self.local_photos();
        photos.extend(self.photos_removed_since_save());
        photos
    }

    /// Photos on the device the last save held that the draft no longer
    /// does.
    fn photos_removed_since_save(&self) -> Vec<String> {
        self.saved
            .iter()
            .flat_map(|s| local_paths(&s.photos))
            .filter(|p| !local_paths(&self.photos).any(|q| q == *p))
            .cloned()
            .collect()
    }
}

/// The drafts stored as `bytes`, or `None` if they can't be read.
pub fn stored_drafts(bytes: &[u8]) -> Option<Vec<Draft>> {
    let mut drafts: Vec<serde_json::Value> = serde_json::from_slice(bytes).ok()?;
    for draft in &mut drafts {
        join_photos(draft);
        if let Some(saved) = draft.get_mut("saved") {
            join_photos(saved);
        }
    }
    serde_json::from_value(serde_json::Value::Array(drafts)).ok()
}

/// A draft, or its save, as stored before an edit could put the server's
/// photos among the device's: its paths in `photos` and the server's photos
/// in `retained_images`, which went first, become one list in that order.
fn join_photos(stored: &mut serde_json::Value) {
    let Some(fields) = stored.as_object_mut() else {
        return;
    };
    let Some(remote) = fields.remove("retained_images") else {
        return;
    };
    let local = fields.remove("photos").unwrap_or_default();
    let tagged = |tag: &str, photos: serde_json::Value| match photos {
        serde_json::Value::Array(photos) => photos
            .into_iter()
            .map(|photo| serde_json::json!({ tag: photo }))
            .collect(),
        _ => vec![],
    };
    let mut photos = tagged("Remote", remote);
    photos.extend(tagged("Local", local));
    fields.insert("photos".into(), photos.into());
}

/// Explore filters. Dates are `YYYY-MM-DD`.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Filters {
    pub taxon: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// Only the signed-in user's occurrences ("Yours"). Ignored while no one
    /// is signed in.
    #[serde(default)]
    pub mine: bool,
}

/// How big Explore's grid cards are. Automatic leaves it to the shell, which
/// picks by the width it has; pinching the grid or choosing in Account sets
/// one of the others. Kept per device, since the right size depends on the
/// screen.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub enum GridSize {
    #[default]
    Automatic,
    Small,
    Medium,
    Large,
    /// One card per row.
    ExtraLarge,
}

/// How Explore shows its results. Kept per device, like the grid size.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub enum ExploreMode {
    #[default]
    Grid,
    List,
    Map,
}

#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Bbox {
    pub min_lat: f64,
    pub min_lng: f64,
    pub max_lat: f64,
    pub max_lng: f64,
}
