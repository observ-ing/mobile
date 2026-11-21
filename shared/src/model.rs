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
    pub photos: Vec<String>,
    pub retained_images: Vec<RemoteImage>,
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
}

/// The fields of a draft that editing changes, as they were at a save.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub photos: Vec<String>,
    pub retained_images: Vec<RemoteImage>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub uncertainty_meters: Option<i32>,
    pub event_date: Option<String>,
    pub remarks: String,
    pub taxon: Option<TaxonPick>,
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
            retained_images: self.retained_images.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            uncertainty_meters: self.uncertainty_meters,
            event_date: self.event_date.clone(),
            remarks: self.remarks.clone(),
            taxon: self.taxon.clone(),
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
        let added = self
            .photos
            .iter()
            .filter(|p| !saved.photos.contains(p))
            .cloned()
            .collect();
        self.photos = saved.photos.clone();
        self.retained_images = saved.retained_images.clone();
        self.latitude = saved.latitude;
        self.longitude = saved.longitude;
        self.uncertainty_meters = saved.uncertainty_meters;
        self.event_date = saved.event_date.clone();
        self.remarks = saved.remarks.clone();
        self.taxon = saved.taxon.clone();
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

    /// Every photo the draft holds now or held at its last save, whose
    /// files go when the draft does.
    pub fn all_photos(&self) -> Vec<String> {
        let mut photos = self.photos.clone();
        photos.extend(self.photos_removed_since_save());
        photos
    }

    /// Photos the last save held that the draft no longer does.
    fn photos_removed_since_save(&self) -> Vec<String> {
        self.saved
            .iter()
            .flat_map(|s| &s.photos)
            .filter(|p| !self.photos.contains(p))
            .cloned()
            .collect()
    }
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
