//! The app: every decision the two shells share. The shells render the
//! [`ViewModel`], send [`Event`]s, and carry out [`Effect`]s.

use crux_core::{
    App, Command,
    macros::effect,
    render::{RenderOperation, render},
};
use crux_http::{HttpError, HttpRequest};
use crux_kv::{KeyValueOperation, command::KeyValue};
use facet::Facet;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    api::{
        self, Identification, InatAccount, MeResponse, Occurrence, OccurrenceDetail,
        OccurrenceList, Preferences, SavedRecord, TaxaResponse,
    },
    capabilities::{
        DelayOperation, FileOperation, FileResult, Fix, LocationOperation, current_location, delay,
        file_request,
    },
    identifications::{Detail, IdentificationsView},
    model::{
        Bbox, Draft, DraftStatus, ExploreMode, Filters, GridSize, NewPhoto, Photo, RemoteImage,
        TaxonPick, User, stored_drafts,
    },
    names::{NamePart, name_parts},
    tid,
    visual_id::{VisualIdSubject, VisualIdView},
};

pub const DRAFTS_KEY: &str = "drafts";
pub const EXPLORE_CACHE_KEY: &str = "explore_cache";
pub const GRID_SIZE_KEY: &str = "grid_size";
pub const EXPLORE_MODE_KEY: &str = "explore_mode";
/// Whether "Yours" is on. The other filters are not kept between launches.
pub const YOURS_KEY: &str = "yours";
/// Occurrences sent but not yet indexed, with the photos kept for them.
pub const SENT_KEY: &str = "sent";
/// What is known of the user's iNaturalist account, for when the app is
/// offline or hasn't checked yet.
pub const INAT_KEY: &str = "inat";
/// Reloads of the user's own occurrences that can leave out a sent one
/// before it is given up, in case the server never indexes it.
const SENT_MISSES: u32 = 10;
/// How often, after a send, to check whether the server has indexed it.
const SENT_CHECKS: u32 = 4;
/// How many explore results are saved for viewing offline.
const CACHED_OCCURRENCES: usize = 200;

pub(crate) type Http = crux_http::Http<Effect, Event>;

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// The session token is missing, expired, or revoked.
    Unauthorized,
    /// No answer from the server.
    Network(String),
    /// The server answered with an error.
    Server(String),
}

impl ApiError {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::Unauthorized => "Sign in again to continue.".into(),
            Self::Network(_) => "Can't reach observ.ing.".into(),
            Self::Server(message) => message.clone(),
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Facet, Serialize, Deserialize, Debug)]
#[repr(C)]
pub enum Event {
    /// Sent once at launch with the stored session token, if any.
    Started {
        token: Option<String>,
        online: bool,
        base_url: Option<String>,
        /// The `file:` URL of the shell's photo directory, where photos
        /// shown from the device are.
        photos_url: Option<String>,
    },
    ConnectivityChanged {
        online: bool,
    },
    SignedIn {
        token: String,
    },
    SignedOut,

    /// Start a new occurrence from photos the shell has saved. `now` is the
    /// current time, ISO 8601 with offset, used when no photo is dated.
    NewDraft {
        id: String,
        now: String,
        photos: Vec<NewPhoto>,
        use_device_location: bool,
    },
    /// Start editing an occurrence that is in the explore list or the
    /// user's own list.
    EditOccurrence {
        id: String,
        uri: String,
    },
    AddPhotos {
        id: String,
        photos: Vec<NewPhoto>,
    },
    RemovePhoto {
        id: String,
        path: String,
    },
    RemoveRetainedImage {
        id: String,
        cid: String,
    },
    /// Move one of the draft's photos, from the device or the server, to
    /// place `to` among them, or last if `to` is past the end.
    MovePhoto {
        id: String,
        photo: Photo,
        to: u32,
    },
    SetRemarks {
        id: String,
        remarks: String,
    },
    SetEventDate {
        id: String,
        date: Option<String>,
    },
    SetLocation {
        id: String,
        latitude: f64,
        longitude: f64,
        uncertainty_meters: Option<i32>,
    },
    UseDeviceLocation {
        id: String,
    },
    SetTaxon {
        id: String,
        taxon: Option<TaxonPick>,
    },
    /// Also post the new occurrence to iNaturalist, or not.
    SetCrosspost {
        id: String,
        on: bool,
    },
    /// Queue the draft for upload.
    SubmitDraft {
        id: String,
    },
    /// Queue every saved draft that can be sent. Ones the server rejected
    /// are left for the user to fix and submit one by one.
    SubmitSaved,
    /// Keep the draft as it is now, so discarding changes comes back here.
    SaveDraft {
        id: String,
    },
    /// Throw away the changes made since the draft's last save. A draft
    /// never saved goes, with its photos.
    DiscardChanges {
        id: String,
    },
    /// Discard the draft, saved changes and all, or, for a deletion, stop it.
    DeleteDraft {
        id: String,
    },
    /// Turn an edit's draft into a deletion of the occurrence it edits,
    /// queued like an upload. The occurrence is hidden at once.
    DeleteOccurrence {
        id: String,
    },
    SyncNow,

    SetFilters(Filters),
    /// Search a map area, or `None` to go back to the unbounded feed.
    SearchArea(Option<Bbox>),
    RefreshExplore,
    LoadMoreExplore,
    LoadMine,
    SearchTaxa {
        query: String,
    },
    /// Load the identifications of the occurrence at `uri`, or load them
    /// again. Until they have, and after, they are in the view model's
    /// `identifications`.
    LoadIdentifications {
        uri: String,
    },
    /// Identify the occurrence at `uri` as `taxon`.
    Identify {
        uri: String,
        taxon: TaxonPick,
    },
    /// Identify the occurrence at `uri` as what it is shown as.
    Agree {
        uri: String,
    },
    /// Make the user's latest identification again, now that the occurrence
    /// has changed.
    ConfirmIdentification {
        uri: String,
    },
    /// Delete the user's latest identification of the occurrence at `uri`.
    WithdrawIdentification {
        uri: String,
    },
    /// Ask what is in a first photo, answered in the view model's
    /// `visual_id`, or `None` to let go of the answer.
    IdentifyPhoto {
        subject: Option<VisualIdSubject>,
    },
    SetGridSize(GridSize),
    SetExploreMode(ExploreMode),

    #[serde(skip)]
    #[facet(skip)]
    DraftsLoaded(Option<Vec<u8>>),
    #[serde(skip)]
    #[facet(skip)]
    ExploreCacheLoaded(Option<Vec<u8>>),
    #[serde(skip)]
    #[facet(skip)]
    GridSizeLoaded(Option<Vec<u8>>),
    #[serde(skip)]
    #[facet(skip)]
    ExploreModeLoaded(Option<Vec<u8>>),
    #[serde(skip)]
    #[facet(skip)]
    YoursLoaded(Option<Vec<u8>>),
    #[serde(skip)]
    #[facet(skip)]
    SentLoaded(Option<Vec<u8>>),
    /// Time to see whether the server has indexed what was sent.
    #[serde(skip)]
    #[facet(skip)]
    CheckSent {
        attempt: u32,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotUser(#[facet(opaque)] ApiResult<MeResponse>),
    #[serde(skip)]
    #[facet(skip)]
    GotExplore {
        generation: u32,
        append: bool,
        #[facet(opaque)]
        result: ApiResult<OccurrenceList>,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotMine(#[facet(opaque)] ApiResult<OccurrenceList>),
    #[serde(skip)]
    #[facet(skip)]
    InatLoaded(Option<Vec<u8>>),
    /// `generation` is the check of the account this answers, as for
    /// `GotExplore`.
    #[serde(skip)]
    #[facet(skip)]
    GotInatAccount {
        generation: u32,
        #[facet(opaque)]
        result: ApiResult<InatAccount>,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotPreferences {
        generation: u32,
        #[facet(opaque)]
        result: ApiResult<Preferences>,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotTaxa {
        query: String,
        #[facet(opaque)]
        result: ApiResult<TaxaResponse>,
    },
    /// `generation` is the load this answers, as for `GotExplore`. `None`
    /// when the server doesn't have the occurrence.
    #[serde(skip)]
    #[facet(skip)]
    GotIdentifications {
        uri: String,
        generation: u32,
        #[facet(opaque)]
        result: ApiResult<Option<Box<OccurrenceDetail>>>,
    },
    /// The answer to posting `identification`, whose own URI is not known
    /// until then.
    #[serde(skip)]
    #[facet(skip)]
    Identified {
        uri: String,
        #[facet(opaque)]
        identification: Identification,
        #[facet(opaque)]
        result: ApiResult<SavedRecord>,
    },
    #[serde(skip)]
    #[facet(skip)]
    IdentificationWithdrawn {
        uri: String,
        identification_uri: String,
        #[facet(opaque)]
        result: ApiResult<()>,
    },
    /// Time to see whether the server has indexed the user's identification
    /// or its withdrawal.
    #[serde(skip)]
    #[facet(skip)]
    CheckIdentifications {
        uri: String,
        attempt: u32,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotVisualId {
        generation: u32,
        result: FileResult,
    },
    #[serde(skip)]
    #[facet(skip)]
    GotLocation {
        id: String,
        fix: Option<Fix>,
        /// The draft's coordinates when the fix was asked for.
        replacing: (Option<f64>, Option<f64>),
        /// Asked for by starting the draft, not by the user, so the fix
        /// belongs with the draft's last save too.
        initial: bool,
    },
    #[serde(skip)]
    #[facet(skip)]
    Submitted {
        id: String,
        result: FileResult,
    },
    #[serde(skip)]
    #[facet(skip)]
    DeleteSent {
        id: String,
        #[facet(opaque)]
        result: ApiResult<()>,
    },
    #[serde(skip)]
    #[facet(skip)]
    Stored,
}

#[effect(facet_typegen)]
#[derive(Debug)]
pub enum Effect {
    Render(RenderOperation),
    Http(HttpRequest),
    KeyValue(KeyValueOperation),
    Location(LocationOperation),
    File(FileOperation),
    Delay(DelayOperation),
}

/// An occurrence the server has saved but not yet indexed, shown in place of
/// the server's older copy, or, new, at the top of the lists, until it has.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sent {
    pub occurrence: Occurrence,
    /// A new occurrence rather than an edit.
    pub new: bool,
    /// The photos sent with it, kept on the device and shown until the
    /// server's copy has them.
    pub photos: Vec<String>,
    /// Reloads of the user's own occurrences that came back without it.
    #[serde(default)]
    pub misses: u32,
}

#[derive(Default, Debug)]
pub struct Model {
    pub base_url: String,
    pub photos_url: String,
    pub token: Option<String>,
    pub user: Option<User>,
    pub online: bool,
    pub drafts: Vec<Draft>,
    pub filters: Filters,
    pub area: Option<Bbox>,
    pub explore: Vec<Occurrence>,
    pub cursor: Option<String>,
    pub explore_loading: bool,
    pub explore_error: Option<String>,
    pub explore_from_cache: bool,
    /// A fresh load has succeeded this session, so the saved list is stale.
    pub explore_loaded: bool,
    /// Bumped on every reload so answers to superseded requests are dropped.
    pub explore_generation: u32,
    pub mine: Vec<Occurrence>,
    /// Edits and new occurrences the server has saved but not yet indexed.
    pub sent: Vec<Sent>,
    /// Occurrences deleted this session, left out of what the server sends
    /// until it has indexed the deletion.
    pub deleted: Vec<String>,
    /// Drafts waiting for the device's location.
    pub locating: Vec<String>,
    pub taxon_query: String,
    pub taxon_results: Vec<TaxonPick>,
    /// The identifications of the occurrences last looked at, the latest
    /// last.
    pub(crate) details: Vec<Detail>,
    /// Bumped on every load of identifications, as for explore.
    pub(crate) detail_generation: u32,
    /// What was asked about a photo, and the answer.
    pub(crate) visual_id: Option<VisualIdView>,
    /// Bumped on every photo asked about, as for explore.
    pub(crate) visual_id_generation: u32,
    pub grid_size: GridSize,
    pub explore_mode: ExploreMode,
    pub inat: Inat,
    /// Bumped on every check of the iNaturalist account, and on signing
    /// out, so answers to superseded checks are dropped.
    pub inat_generation: u32,
}

/// What the app knows of the user's iNaturalist account, which a new
/// occurrence may also be posted to. Kept between launches, and until a
/// check of it succeeds.
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Inat {
    /// Never checked, or signed out.
    #[default]
    Unknown,
    /// None linked, or the server doesn't post to iNaturalist.
    Unlinked,
    /// Linked, with the user's preference for new occurrences: posted, but
    /// only with photos if `require_photos`.
    Linked {
        crosspost: bool,
        require_photos: bool,
    },
}

impl Inat {
    /// Whether `draft` would be posted to iNaturalist, if it can be.
    pub fn crosspost(self, draft: &Draft) -> Option<bool> {
        let Self::Linked {
            crosspost,
            require_photos,
        } = self
        else {
            return None;
        };
        if draft.remote_uri.is_some() || draft.deleting {
            return None;
        }
        let default = crosspost && (!require_photos || !draft.photos.is_empty());
        Some(draft.crosspost.unwrap_or(default))
    }

    /// What to ask of the server for `draft` when it is sent: the user's
    /// choice, else their preference as it is then. `None` while that
    /// waits on the account being known.
    fn crosspost_to_send(self, draft: &Draft) -> Option<Option<bool>> {
        match self {
            _ if draft.remote_uri.is_some() || draft.deleting => Some(None),
            // The server posts only for a linked account, so a choice made
            // when it was can be sent as it is.
            Self::Unknown => draft.crosspost.map(Some),
            _ => Some(self.crosspost(draft)),
        }
    }
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DraftView {
    pub id: String,
    pub is_edit: bool,
    /// It deletes the occurrence it was opened from rather than editing it.
    pub deleting: bool,
    /// It holds something the server doesn't: always for a new occurrence,
    /// and for an edit, a difference from the occurrence as last loaded.
    pub has_changes: bool,
    /// It has been saved (or uploaded), so discarding its changes goes back
    /// to that save rather than dropping it.
    pub saved: bool,
    /// Discarding its changes would lose something: it differs from its
    /// last save, or, never saved, it is new or differs from the server.
    pub has_unsaved_changes: bool,
    /// In their order, with the server's photos at full URLs.
    pub photos: Vec<Photo>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub uncertainty_meters: Option<i32>,
    pub event_date: Option<String>,
    pub remarks: String,
    pub taxon: Option<TaxonPick>,
    /// The taxon's scientific name in the styles it is set in; empty
    /// without a taxon.
    pub taxon_name_parts: Vec<NamePart>,
    /// It can also be posted to iNaturalist: it's new, and the user has
    /// linked an account.
    pub offers_crosspost: bool,
    /// It would be posted to iNaturalist.
    pub crosspost: bool,
    pub status: DraftStatus,
    pub can_submit: bool,
    /// Waiting for the device's location.
    pub locating: bool,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OccurrenceView {
    pub uri: String,
    /// Common name, else scientific name, else "Unidentified".
    pub title: String,
    /// The title in the styles it is set in: a scientific name in its parts,
    /// anything else upright.
    pub title_parts: Vec<NamePart>,
    pub scientific_name: Option<String>,
    /// The scientific name in the styles it is set in; empty without one.
    pub scientific_name_parts: Vec<NamePart>,
    pub observer: String,
    pub observer_avatar: Option<String>,
    /// The rank of the identification, as the server sends it ("species").
    pub rank: Option<String>,
    pub event_date: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// How far from the coordinates the occurrence may have been.
    pub uncertainty_meters: Option<i32>,
    pub remarks: Option<String>,
    pub thumb_url: Option<String>,
    pub image_urls: Vec<String>,
    /// The signed-in user observed it, so it can be edited.
    pub is_mine: bool,
    /// Shown with an edit saved on this device that hasn't reached the
    /// server, so no one else sees it yet.
    pub has_unsent_changes: bool,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ViewModel {
    pub user: Option<User>,
    pub signed_in: bool,
    pub online: bool,
    pub drafts: Vec<DraftView>,
    pub explore: Vec<OccurrenceView>,
    pub explore_loading: bool,
    pub explore_error: Option<String>,
    /// The list is what was saved from an earlier session, not a fresh load.
    pub explore_from_cache: bool,
    pub can_load_more: bool,
    pub filters: Filters,
    pub area: Option<Bbox>,
    pub mine: Vec<OccurrenceView>,
    /// URIs of occurrences deleted or waiting to be, which the lists leave
    /// out.
    pub deleted: Vec<String>,
    pub taxon_results: Vec<TaxonResult>,
    /// Of the occurrences last looked at, by [`Event::LoadIdentifications`].
    pub identifications: Vec<IdentificationsView>,
    /// The answer to [`Event::IdentifyPhoto`], `None` when not asked.
    pub visual_id: Option<VisualIdView>,
    pub grid_size: GridSize,
    pub explore_mode: ExploreMode,
}

/// A taxon found by the taxon search, with its scientific name in the
/// styles it is set in.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TaxonResult {
    pub taxon: TaxonPick,
    pub name_parts: Vec<NamePart>,
}

#[derive(Default)]
pub struct Observing;

pub(crate) fn api_result<T>(result: crux_http::Result<crux_http::Response<T>>) -> ApiResult<T> {
    match result {
        Ok(mut response) => response
            .take_body()
            .ok_or_else(|| ApiError::Server("Empty response.".into())),
        Err(error) => Err(api_error(error)),
    }
}

pub(crate) fn api_error(error: HttpError) -> ApiError {
    match error {
        HttpError::Http { code: 401, .. } => ApiError::Unauthorized,
        HttpError::Http { code, body, .. } => {
            ApiError::Server(server_message(code, &String::from_utf8_lossy(&body)))
        }
        HttpError::Json(message) => ApiError::Server(message),
        error => ApiError::Network(error.to_string()),
    }
}

/// The `error` field of the server's JSON error body, else a generic message.
pub(crate) fn server_message(status: u16, body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("error")?.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("Server error {status}."))
}

pub(crate) fn absolute(base: &str, url: &str) -> String {
    if url.starts_with('/') {
        format!("{base}{url}")
    } else {
        url.to_string()
    }
}

impl Model {
    fn get<T, F>(&self, url: String, event: F) -> Command<Effect, Event>
    where
        T: DeserializeOwned + Send + 'static,
        F: FnOnce(ApiResult<T>) -> Event + Send + 'static,
    {
        let mut request = Http::get(url);
        if let Some(token) = &self.token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        request
            .expect_json::<T>()
            .build()
            .map(api_result)
            .then_send(event)
    }

    fn fetch_user(&self) -> Command<Effect, Event> {
        self.get(format!("{}/oauth/me", self.base_url), Event::GotUser)
    }

    /// Check the signed-in user's iNaturalist account, when online.
    fn fetch_inat(&mut self) -> Command<Effect, Event> {
        let Some(token) = &self.token else {
            return Command::done();
        };
        if self.user.is_none() || !self.online {
            return Command::done();
        }
        self.inat_generation += 1;
        let generation = self.inat_generation;
        Http::get(format!("{}/api/inat/account", self.base_url))
            .header("authorization", format!("Bearer {token}"))
            .expect_json::<InatAccount>()
            .build()
            .map(|result| match result {
                // A server that doesn't post to iNaturalist.
                Err(HttpError::Http { code: 404, .. }) => Ok(InatAccount {
                    enabled: false,
                    login: None,
                }),
                result => api_result(result),
            })
            .then_send(move |result| Event::GotInatAccount { generation, result })
    }

    /// Settle what is known of the iNaturalist account, keep it, and send
    /// any upload that was waiting on it.
    fn set_inat(&mut self, inat: Inat) -> Command<Effect, Event> {
        self.inat = inat;
        Command::all([self.persist_inat(), self.sync(), render()])
    }

    fn persist_inat(&self) -> Command<Effect, Event> {
        let bytes = serde_json::to_vec(&self.inat).unwrap_or_default();
        KeyValue::set(INAT_KEY, bytes).then_send(|_| Event::Stored)
    }

    /// Fetch the signed-in user's own occurrences, when online.
    fn load_mine(&self) -> Command<Effect, Event> {
        match &self.user {
            Some(user) if self.online => self.get(
                api::profile_feed_url(&self.base_url, &user.did),
                Event::GotMine,
            ),
            _ => Command::done(),
        }
    }

    fn persist_drafts(&self) -> Command<Effect, Event> {
        let bytes = serde_json::to_vec(&self.drafts).unwrap_or_default();
        KeyValue::set(DRAFTS_KEY, bytes).then_send(|_| Event::Stored)
    }

    fn delete_photos(photo_paths: Vec<String>) -> Command<Effect, Event> {
        if photo_paths.is_empty() {
            return Command::done();
        }
        file_request(FileOperation::Delete { photo_paths }).then_send(|_| Event::Stored)
    }

    /// Signs out, and reloads explore if it was showing only this user's
    /// occurrences.
    pub(crate) fn sign_out(&mut self) -> Command<Effect, Event> {
        self.token = None;
        self.user = None;
        self.inat = Inat::Unknown;
        self.inat_generation += 1;
        self.mine.clear();
        let photos = self.sent.drain(..).flat_map(|s| s.photos).collect();
        let forget = Command::all([
            Self::delete_photos(photos),
            self.persist_sent(),
            self.persist_inat(),
        ]);
        if self.filters.mine {
            self.filters.mine = false;
            return Command::all([forget, self.persist_yours(), self.reload_explore()]);
        }
        forget
    }

    fn persist_sent(&self) -> Command<Effect, Event> {
        let bytes = serde_json::to_vec(&self.sent).unwrap_or_default();
        KeyValue::set(SENT_KEY, bytes).then_send(|_| Event::Stored)
    }

    /// Stop showing what was sent of the occurrence at `uri`.
    fn forget_sent(&mut self, uri: &str) -> Command<Effect, Event> {
        let mut photos = vec![];
        self.sent.retain(|s| {
            let keep = s.occurrence.uri != uri;
            if !keep {
                photos.extend(s.photos.clone());
            }
            keep
        });
        Command::all([Self::delete_photos(photos), self.persist_sent()])
    }

    /// Check again, after a wait, whether the server has indexed what was
    /// sent: `attempt` is how many checks have been made.
    fn check_sent_later(attempt: u32) -> Command<Effect, Event> {
        if attempt >= SENT_CHECKS {
            return Command::done();
        }
        // 3, 6, 12 and 24 seconds apart.
        delay(3000 << attempt).then_send(move |_| Event::CheckSent {
            attempt: attempt + 1,
        })
    }

    fn persist_yours(&self) -> Command<Effect, Event> {
        let bytes = serde_json::to_vec(&self.filters.mine).unwrap_or_default();
        KeyValue::set(YOURS_KEY, bytes).then_send(|_| Event::Stored)
    }

    /// Show each sent occurrence in place of the server's copies until
    /// `fetched`, just loaded from the server, shows it has indexed it; then
    /// show the server's copy everywhere, and let go of the photos kept for
    /// it. Only fetched copies count, since the lists already hold the sent
    /// occurrences themselves. A new one is also put at the top of `mine`,
    /// and of explore if it passes the filters, when a reload leaves it out.
    ///
    /// `from_mine` says `fetched` is the user's own occurrences, where a
    /// sent one should be once indexed; after too many reloads without it,
    /// it is given up.
    pub(crate) fn show_sent(
        &mut self,
        fetched: &[Occurrence],
        from_mine: bool,
    ) -> Command<Effect, Event> {
        let before = self.sent.clone();
        let mut indexed = vec![];
        let mut done_with = vec![];
        self.sent.retain_mut(|sent| {
            let fresh = fetched
                .iter()
                .find(|o| o.uri == sent.occurrence.uri && o.has_indexed(&sent.occurrence));
            if let Some(fresh) = fresh {
                indexed.push(fresh.clone());
            } else if from_mine {
                sent.misses += 1;
            }
            let keep = fresh.is_none() && sent.misses < SENT_MISSES;
            if !keep {
                done_with.extend(sent.photos.clone());
            }
            keep
        });
        let sent: Vec<&Occurrence> = self.sent.iter().map(|s| &s.occurrence).collect();
        for shown in self.mine.iter_mut().chain(&mut self.explore) {
            if let Some(copy) = sent
                .iter()
                .copied()
                .chain(&indexed)
                .find(|o| o.uri == shown.uri)
            {
                shown.clone_from(copy);
            }
        }
        let observer = self.observer();
        let new: Vec<&Occurrence> = self
            .sent
            .iter()
            .filter(|s| s.new)
            .map(|s| &s.occurrence)
            .collect();
        let in_explore: Vec<&Occurrence> = new
            .iter()
            .copied()
            .filter(|o| {
                o.matches(&self.filters, observer) && self.area.as_ref().is_none_or(|a| o.is_in(a))
            })
            .collect();
        for (list, uploads) in [(&mut self.mine, &new), (&mut self.explore, &in_explore)] {
            // Oldest first, so the newest ends up on top.
            for upload in uploads {
                if !list.iter().any(|o| o.uri == upload.uri) {
                    list.insert(0, (*upload).clone());
                }
            }
        }
        if self.sent == before {
            return Command::done();
        }
        let mut commands = vec![Self::delete_photos(done_with), self.persist_sent()];
        // The name sent with one adds an identification, which wasn't there
        // to load until now, and can be indexed a moment after it.
        for occurrence in indexed {
            if self.detail(&occurrence.uri).is_some() {
                commands.push(self.load_identifications(&occurrence.uri));
                commands.push(Self::check_identifications_later(occurrence.uri, 0));
            }
        }
        Command::all(commands)
    }

    /// Whether `draft` holds anything the server doesn't. An edit of an
    /// occurrence no longer loaded counts as changed, to be safe.
    fn has_changes(&self, draft: &Draft) -> bool {
        let Some(uri) = &draft.remote_uri else {
            return true;
        };
        let Some(occurrence) = self
            .mine
            .iter()
            .chain(&self.explore)
            .find(|o| &o.uri == uri)
        else {
            return true;
        };
        let mut unchanged = occurrence.to_draft(draft.id.clone());
        unchanged.status = draft.status.clone();
        unchanged.saved = draft.saved.clone();
        unchanged != *draft
    }

    /// Whether discarding the changes to `draft` would lose anything.
    fn has_unsaved_changes(&self, draft: &Draft) -> bool {
        draft
            .changed_since_save()
            .unwrap_or_else(|| self.has_changes(draft))
    }

    /// Whether the occurrence at `uri` has been deleted or is waiting to be.
    fn hidden(&self, uri: &str) -> bool {
        self.deleted.iter().any(|d| d == uri)
            || self
                .drafts
                .iter()
                .any(|d| d.deleting && d.remote_uri.as_deref() == Some(uri))
    }

    /// Save explore's results for viewing offline, unless they are limited
    /// to one user: the cache is shown whatever the filters are, so they
    /// would come back offline as everyone's, possibly under another
    /// account.
    fn save_explore_cache(&self) -> Command<Effect, Event> {
        if self.observer().is_some() {
            return Command::done();
        }
        let saved = OccurrenceList {
            occurrences: self
                .explore
                .iter()
                .take(CACHED_OCCURRENCES)
                .cloned()
                .collect(),
            cursor: None,
        };
        KeyValue::set(
            EXPLORE_CACHE_KEY,
            serde_json::to_vec(&saved).unwrap_or_default(),
        )
        .then_send(|_| Event::Stored)
    }

    /// The DID explore is limited to, when "Yours" is on and someone is
    /// signed in.
    fn observer(&self) -> Option<&str> {
        self.user
            .as_ref()
            .filter(|_| self.filters.mine)
            .map(|u| u.did.as_str())
    }

    /// The draft with this id, unless it is mid-upload or a deletion.
    fn editable(&self, id: &str) -> Option<&Draft> {
        self.drafts.iter().find(|d| d.id == id && d.is_editable())
    }

    fn editable_mut(&mut self, id: &str) -> Option<&mut Draft> {
        self.drafts
            .iter_mut()
            .find(|d| d.id == id && d.is_editable())
    }

    /// Change a draft that is not mid-upload or a deletion, then save.
    fn edit(&mut self, id: &str, change: impl FnOnce(&mut Draft)) -> Command<Effect, Event> {
        let Some(draft) = self.editable_mut(id) else {
            return Command::done();
        };
        change(draft);
        // Remember what discarding the change should put back.
        if let Some(saved) = &mut draft.saved
            && draft.status != DraftStatus::Editing
        {
            saved.status = draft.status.clone();
        }
        draft.status = DraftStatus::Editing;
        Command::all([self.persist_drafts(), render()])
    }

    /// Start uploading the next queued draft, if the device is online and
    /// signed in and nothing is uploading. One at a time keeps memory use
    /// down and keeps occurrences in the order they were queued.
    fn sync(&mut self) -> Command<Effect, Event> {
        let Some(token) = self.token.clone() else {
            return Command::done();
        };
        if !self.online
            || self
                .drafts
                .iter()
                .any(|d| d.status == DraftStatus::Uploading)
        {
            return Command::done();
        }
        let url = format!("{}/api/occurrences", self.base_url);
        let Some(draft) = self
            .drafts
            .iter_mut()
            .find(|d| d.status == DraftStatus::Queued)
        else {
            return Command::done();
        };
        if draft.deleting {
            let Some(uri) = &draft.remote_uri else {
                return Command::done();
            };
            draft.status = DraftStatus::Uploading;
            let id = draft.id.clone();
            return Http::delete(api::occurrence_url(&self.base_url, uri))
                .header("authorization", format!("Bearer {token}"))
                .build()
                .map(|result| result.map(|_| ()).map_err(api_error))
                .then_send(move |result| Event::DeleteSent { id, result });
        }
        // The rest of the queue waits behind it, keeping their order.
        let Some(crosspost) = self.inat.crosspost_to_send(draft) else {
            return Command::done();
        };
        let Some(json) = api::occurrence_body(draft, crosspost) else {
            draft.status = DraftStatus::Editing;
            return Command::done();
        };
        draft.status = DraftStatus::Uploading;
        let id = draft.id.clone();
        let method = if draft.remote_uri.is_some() {
            "PUT"
        } else {
            "POST"
        };
        file_request(FileOperation::Submit {
            method: method.into(),
            url,
            token,
            json,
            photo_paths: draft.local_photos(),
        })
        .then_send(move |result| Event::Submitted { id, result })
    }

    /// Load explore from the top: the map area if one is set, else the feed.
    fn reload_explore(&mut self) -> Command<Effect, Event> {
        self.explore_generation += 1;
        self.explore_error = None;
        if !self.online {
            self.explore_loading = false;
            return render();
        }
        self.explore_loading = true;
        let url = match &self.area {
            Some(area) => api::bbox_url(&self.base_url, area),
            None => api::explore_url(&self.base_url, &self.filters, self.observer(), None),
        };
        let generation = self.explore_generation;
        let fetch = self.get(url, move |result| Event::GotExplore {
            generation,
            append: false,
            result,
        });
        Command::all([fetch, render()])
    }

    /// The occurrence as the user last saved an edit of it, while that edit
    /// hasn't reached the server, and whether the edit changes anything.
    /// Changes made since the save, which may yet be discarded, don't show.
    /// Also returns the edit's photos, in its order, the ones it adds being
    /// on the device.
    pub(crate) fn with_saved_edit(
        &self,
        occurrence: &Occurrence,
    ) -> Option<(Occurrence, bool, Vec<Photo>)> {
        let draft = self
            .drafts
            .iter()
            .find(|d| d.remote_uri.as_ref() == Some(&occurrence.uri) && !d.deleting)?
            .as_saved()?;
        let mut edited = occurrence.with_edit(&draft, String::new());
        // Not a new revision until the server has it.
        edited.cid.clone_from(&occurrence.cid);
        let changed = edited != *occurrence || !draft.local_photos().is_empty();
        Some((edited, changed, draft.photos))
    }

    pub(crate) fn occurrence_view(&self, occurrence: &Occurrence) -> OccurrenceView {
        // Photos sent but not yet on the server's copy.
        let sent = self
            .sent
            .iter()
            .filter(|s| s.occurrence.uri == occurrence.uri)
            .flat_map(|s| s.photos.iter().cloned().map(Photo::Local));
        match self.with_saved_edit(occurrence) {
            // The photos of an edit saved since, in its order, ahead of
            // those sent.
            Some((edited, changed, photos)) => {
                let photos: Vec<Photo> = photos.into_iter().chain(sent).collect();
                self.view_of(&edited, changed, &photos)
            }
            None => {
                let photos: Vec<Photo> = occurrence.photos().chain(sent).collect();
                self.view_of(occurrence, false, &photos)
            }
        }
    }

    /// `photos` are the photos to show, in order, in place of the
    /// occurrence's.
    fn view_of(
        &self,
        occurrence: &Occurrence,
        has_unsent_changes: bool,
        photos: &[Photo],
    ) -> OccurrenceView {
        let taxonomy = occurrence.effective_taxonomy.as_ref();
        let scientific_name = taxonomy
            .map(|t| t.scientific_name.clone())
            .or_else(|| occurrence.community_id.clone());
        let image_urls: Vec<String> = photos
            .iter()
            .map(|photo| match photo {
                Photo::Remote(image) => absolute(&self.base_url, &image.url),
                Photo::Local(path) => format!("{}/{path}", self.photos_url),
            })
            .collect();
        let observer = &occurrence.observer;
        let rank = taxonomy.and_then(|t| t.rank.clone());
        let scientific_name_parts = scientific_name
            .as_deref()
            .map(|name| name_parts(name, rank.as_deref()))
            .unwrap_or_default();
        let common_name = taxonomy.and_then(|t| t.vernacular_name.clone());
        // A common name that is the scientific name, as some genera have,
        // is the scientific name, and the shells show it only once.
        let title_parts = match (&common_name, &scientific_name) {
            (None, Some(_)) => scientific_name_parts.clone(),
            (Some(common), Some(scientific)) if common == scientific => {
                scientific_name_parts.clone()
            }
            _ => vec![NamePart {
                text: common_name.clone().unwrap_or_else(|| "Unidentified".into()),
                italic: false,
            }],
        };
        OccurrenceView {
            uri: occurrence.uri.clone(),
            title: common_name
                .or_else(|| scientific_name.clone())
                .unwrap_or_else(|| "Unidentified".into()),
            title_parts,
            scientific_name,
            scientific_name_parts,
            observer: observer.name().to_string(),
            observer_avatar: observer.avatar.clone(),
            rank,
            event_date: occurrence.event_date.clone(),
            latitude: occurrence.location.as_ref().map(|l| l.latitude),
            longitude: occurrence.location.as_ref().map(|l| l.longitude),
            uncertainty_meters: occurrence
                .location
                .as_ref()
                .and_then(|l| l.uncertainty_meters),
            remarks: occurrence.occurrence_remarks.clone(),
            // A photo from the device is its own thumbnail.
            thumb_url: image_urls
                .first()
                .map(|u| u.replacen("/media/blob/", "/media/thumb/", 1)),
            image_urls,
            is_mine: self.user.as_ref().is_some_and(|u| u.did == observer.did),
            has_unsent_changes,
        }
    }
}

impl App for Observing {
    type Event = Event;
    type Model = Model;
    type ViewModel = ViewModel;
    type Effect = Effect;

    #[allow(clippy::too_many_lines)]
    fn update(&self, event: Event, model: &mut Model) -> Command<Effect, Event> {
        match event {
            Event::Started {
                token,
                online,
                base_url,
                photos_url,
            } => {
                model.base_url = base_url.unwrap_or_else(|| api::DEFAULT_BASE_URL.into());
                model.photos_url = photos_url
                    .unwrap_or_default()
                    .trim_end_matches('/')
                    .to_string();
                model.token = token;
                model.online = online;
                let mut commands = vec![
                    KeyValue::get(DRAFTS_KEY).then_send(|r| Event::DraftsLoaded(r.ok().flatten())),
                    KeyValue::get(EXPLORE_CACHE_KEY)
                        .then_send(|r| Event::ExploreCacheLoaded(r.ok().flatten())),
                    KeyValue::get(GRID_SIZE_KEY)
                        .then_send(|r| Event::GridSizeLoaded(r.ok().flatten())),
                    KeyValue::get(EXPLORE_MODE_KEY)
                        .then_send(|r| Event::ExploreModeLoaded(r.ok().flatten())),
                    KeyValue::get(YOURS_KEY).then_send(|r| Event::YoursLoaded(r.ok().flatten())),
                    KeyValue::get(SENT_KEY).then_send(|r| Event::SentLoaded(r.ok().flatten())),
                    KeyValue::get(INAT_KEY).then_send(|r| Event::InatLoaded(r.ok().flatten())),
                    model.reload_explore(),
                ];
                if online && model.token.is_some() {
                    commands.push(model.fetch_user());
                }
                Command::all(commands)
            }
            Event::ConnectivityChanged { online } => {
                // Shells can report the same state more than once, as when
                // the device switches networks.
                if online == model.online {
                    return Command::done();
                }
                model.online = online;
                if !online {
                    return render();
                }
                let mut commands = vec![model.sync(), render()];
                if model.token.is_some() && model.user.is_none() {
                    commands.push(model.fetch_user());
                } else {
                    // It may have changed on the web while offline.
                    commands.push(model.fetch_inat());
                }
                if !model.explore_loaded {
                    commands.push(model.reload_explore());
                }
                commands.push(model.load_missing_identifications());
                commands.push(model.persist_drafts());
                Command::all(commands)
            }
            Event::SignedIn { token } => {
                model.token = Some(token);
                Command::all([model.fetch_user(), model.sync(), render()])
            }
            Event::SignedOut => {
                let logout = match (&model.token, model.online) {
                    (Some(token), true) => Http::post(format!("{}/oauth/logout", model.base_url))
                        .header("authorization", format!("Bearer {token}"))
                        .build()
                        .then_send(|_| Event::Stored),
                    _ => Command::done(),
                };
                let reload = model.sign_out();
                Command::all([logout, reload, render()])
            }

            Event::NewDraft {
                id,
                now,
                photos,
                use_device_location,
            } => {
                let located = photos
                    .iter()
                    .find_map(|p| Some((p.latitude?, p.longitude?, p.accuracy_meters)));
                let rkey = tid::tid(&now, &id);
                let event_date = photos
                    .iter()
                    .find_map(|p| p.taken_at.clone())
                    .unwrap_or(now);
                model.drafts.push(Draft {
                    id: id.clone(),
                    remote_uri: None,
                    rkey,
                    photos: photos.into_iter().map(|p| Photo::Local(p.path)).collect(),
                    latitude: located.map(|l| l.0),
                    longitude: located.map(|l| l.1),
                    uncertainty_meters: located.and_then(|l| l.2),
                    event_date: Some(event_date),
                    remarks: String::new(),
                    taxon: None,
                    status: DraftStatus::Editing,
                    deleting: false,
                    passthrough: Default::default(),
                    saved: None,
                    crosspost: None,
                });
                let locate = if located.is_none() && use_device_location {
                    model.locating.push(id.clone());
                    current_location().then_send(move |fix| Event::GotLocation {
                        id,
                        fix,
                        replacing: (None, None),
                        initial: true,
                    })
                } else {
                    Command::done()
                };
                Command::all([locate, model.persist_drafts(), render()])
            }
            Event::EditOccurrence { id, uri } => {
                if model.hidden(&uri) {
                    return Command::done();
                }
                // An edit not yet sent holds changes the server doesn't have,
                // so pick it up again, under the id the shell is opening.
                if let Some(unsent) = model.drafts.iter_mut().find(|d| {
                    d.remote_uri.as_deref() == Some(&uri) && d.status != DraftStatus::Uploading
                }) {
                    unsent.id = id;
                    return Command::all([model.persist_drafts(), render()]);
                }
                let Some(occurrence) = model
                    .mine
                    .iter()
                    .chain(&model.explore)
                    .find(|o| o.uri == uri)
                else {
                    return Command::done();
                };
                let draft = occurrence.to_draft(id);
                model.drafts.push(draft);
                Command::all([model.persist_drafts(), render()])
            }
            Event::AddPhotos { id, photos } => {
                let paths: Vec<String> = photos.into_iter().map(|p| p.path).collect();
                // The shell has already saved the files, so a draft that
                // can't take them (gone, or mid-upload) must not leave them.
                if model.editable(&id).is_none() {
                    return Model::delete_photos(paths);
                }
                model.edit(&id, |draft| {
                    draft.photos.extend(paths.into_iter().map(Photo::Local));
                })
            }
            Event::RemovePhoto { id, path } => {
                let photo = Photo::Local(path.clone());
                // Delete the file only once the draft has let go of it.
                if !model
                    .editable(&id)
                    .is_some_and(|d| d.photos.contains(&photo))
                {
                    return Command::done();
                }
                let edit = model.edit(&id, |draft| draft.photos.retain(|p| *p != photo));
                // A photo the last save holds stays until the removal is
                // saved, in case the change is discarded.
                let saved = model
                    .drafts
                    .iter()
                    .find(|d| d.id == id)
                    .and_then(|d| d.saved.as_ref())
                    .is_some_and(|s| s.photos.contains(&photo));
                if saved {
                    return edit;
                }
                Command::all([edit, Model::delete_photos(vec![path])])
            }
            Event::RemoveRetainedImage { id, cid } => model.edit(&id, |draft| {
                draft
                    .photos
                    .retain(|p| !matches!(p, Photo::Remote(i) if i.cid == cid));
            }),
            Event::MovePhoto { id, photo, to } => {
                let Some((from, count)) = model.editable(&id).and_then(|d| {
                    let from = d.photos.iter().position(|p| p.is(&photo))?;
                    Some((from, d.photos.len()))
                }) else {
                    return Command::done();
                };
                // Where it lands among the others, so a move to where it
                // already is changes nothing, and leaves a queued draft queued.
                let to = (to as usize).min(count - 1);
                if to == from {
                    return Command::done();
                }
                model.edit(&id, |draft| {
                    let photo = draft.photos.remove(from);
                    draft.photos.insert(to, photo);
                })
            }
            Event::SetRemarks { id, remarks } => model.edit(&id, |draft| draft.remarks = remarks),
            Event::SetEventDate { id, date } => model.edit(&id, |draft| draft.event_date = date),
            Event::SetLocation {
                id,
                latitude,
                longitude,
                uncertainty_meters,
            } => model.edit(&id, |draft| {
                draft.latitude = Some(latitude);
                draft.longitude = Some(longitude);
                draft.uncertainty_meters = uncertainty_meters;
            }),
            Event::UseDeviceLocation { id } => {
                let Some(draft) = model.editable(&id) else {
                    return Command::done();
                };
                let replacing = (draft.latitude, draft.longitude);
                model.locating.push(id.clone());
                let locate = current_location().then_send(move |fix| Event::GotLocation {
                    id,
                    fix,
                    replacing,
                    initial: false,
                });
                Command::all([locate, render()])
            }
            Event::GotLocation {
                id,
                fix,
                replacing,
                initial,
            } => {
                // Once, in case it was asked for more than once.
                if let Some(index) = model.locating.iter().position(|l| *l == id) {
                    model.locating.remove(index);
                }
                let Some(fix) = fix else {
                    return render();
                };
                let Some(draft) = model.editable_mut(&id) else {
                    return render();
                };
                // A fix can take a while. If the user has set a location by
                // then, theirs wins.
                if (draft.latitude, draft.longitude) != replacing {
                    return render();
                }
                // Not an edit by the user, so a queued draft stays queued.
                draft.latitude = Some(fix.latitude);
                draft.longitude = Some(fix.longitude);
                draft.uncertainty_meters = fix.accuracy_meters;
                if let Some(saved) = draft
                    .saved
                    .as_mut()
                    .filter(|s| initial && (s.latitude, s.longitude) == replacing)
                {
                    saved.latitude = draft.latitude;
                    saved.longitude = draft.longitude;
                    saved.uncertainty_meters = draft.uncertainty_meters;
                }
                Command::all([model.persist_drafts(), render()])
            }
            Event::SetTaxon { id, taxon } => model.edit(&id, |draft| draft.taxon = taxon),
            Event::SetCrosspost { id, on } => model.edit(&id, |draft| draft.crosspost = Some(on)),
            Event::SubmitDraft { id } => {
                let Some(draft) = model.drafts.iter_mut().find(|d| d.id == id) else {
                    return Command::done();
                };
                // A deletion sends no fields, so needs no coordinates.
                let sendable = draft.can_submit() || draft.deleting;
                if !sendable || draft.status == DraftStatus::Uploading {
                    return Command::done();
                }
                draft.status = DraftStatus::Queued;
                // Uploading saves it too.
                let removed = if draft.deleting { vec![] } else { draft.save() };
                let sync = model.sync();
                Command::all([
                    Model::delete_photos(removed),
                    sync,
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::SubmitSaved => {
                let mut removed = vec![];
                for draft in &mut model.drafts {
                    if draft.status == DraftStatus::Editing && draft.can_submit() {
                        draft.status = DraftStatus::Queued;
                        removed.extend(draft.save());
                    }
                }
                let sync = model.sync();
                Command::all([
                    Model::delete_photos(removed),
                    sync,
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::SaveDraft { id } => {
                let Some(draft) = model.editable_mut(&id) else {
                    return Command::done();
                };
                let removed = draft.save();
                Command::all([
                    Model::delete_photos(removed),
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::DiscardChanges { id } => {
                let Some(draft) = model.editable_mut(&id) else {
                    return Command::done();
                };
                let Some(saved) = draft.saved.clone() else {
                    return self.update(Event::DeleteDraft { id }, model);
                };
                let added = draft.restore(saved);
                let sync = model.sync();
                Command::all([
                    Model::delete_photos(added),
                    sync,
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::DeleteDraft { id } => {
                let Some(index) = model
                    .drafts
                    .iter()
                    .position(|d| d.id == id && d.status != DraftStatus::Uploading)
                else {
                    return Command::done();
                };
                let draft = model.drafts.remove(index);
                Command::all([
                    Model::delete_photos(draft.all_photos()),
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::DeleteOccurrence { id } => {
                let Some(draft) = model.editable_mut(&id).filter(|d| d.remote_uri.is_some()) else {
                    return Command::done();
                };
                // Photos added to the edit would never be sent.
                let photos = draft.all_photos();
                draft.photos.retain(|p| matches!(p, Photo::Remote(_)));
                draft.saved = None;
                draft.deleting = true;
                draft.status = DraftStatus::Queued;
                let sync = model.sync();
                Command::all([
                    Model::delete_photos(photos),
                    sync,
                    model.persist_drafts(),
                    render(),
                ])
            }
            Event::DeleteSent { id, result } => {
                let Some(index) = model.drafts.iter().position(|d| d.id == id) else {
                    return Command::done();
                };
                let mut commands = vec![];
                let mut keep_syncing = true;
                match result {
                    Ok(()) => {
                        let draft = model.drafts.remove(index);
                        if let Some(uri) = draft.remote_uri {
                            model.explore.retain(|o| o.uri != uri);
                            model.mine.retain(|o| o.uri != uri);
                            commands.push(model.forget_sent(&uri));
                            model.deleted.push(uri);
                        }
                        commands.push(model.save_explore_cache());
                    }
                    Err(ApiError::Unauthorized) => {
                        model.drafts[index].status = DraftStatus::Queued;
                        commands.push(model.sign_out());
                    }
                    Err(ApiError::Server(message)) => {
                        model.drafts[index].status = DraftStatus::Failed(message);
                    }
                    // As with an upload, wait for the connection or the user.
                    Err(ApiError::Network(_)) => {
                        model.drafts[index].status = DraftStatus::Queued;
                        keep_syncing = false;
                    }
                }
                if keep_syncing {
                    commands.push(model.sync());
                }
                commands.push(model.persist_drafts());
                commands.push(render());
                Command::all(commands)
            }
            Event::SyncNow => {
                let sync = model.sync();
                // Linking or the preference may have changed on the web.
                let inat = model.fetch_inat();
                Command::all([sync, inat, model.persist_drafts(), render()])
            }
            Event::Submitted { id, result } => {
                let Some(index) = model.drafts.iter().position(|d| d.id == id) else {
                    return Command::done();
                };
                let mut commands = vec![];
                let mut keep_syncing = true;
                match result {
                    FileResult::Response { status, body } if (200..300).contains(&status) => {
                        let draft = model.drafts.remove(index);
                        // The server indexes the edit a moment after saving
                        // it, so the reloads below can still return the
                        // occurrence as it was.
                        let saved = serde_json::from_str::<SavedRecord>(&body).ok();
                        // A new occurrence, which the reloads below can
                        // still leave out.
                        let new_uri = saved.as_ref().and_then(|r| r.uri.clone());
                        let cid = saved.map(|r| r.cid);
                        let sent = match (&draft.remote_uri, new_uri, cid, &model.user) {
                            (None, Some(uri), Some(cid), Some(user)) => {
                                Some((Occurrence::uploaded(&draft, uri, cid, user), true))
                            }
                            (Some(uri), _, Some(cid), _) => model
                                .mine
                                .iter()
                                .chain(&model.explore)
                                .find(|o| &o.uri == uri)
                                .map(|shown| (shown.with_edit(&draft, cid), false)),
                            _ => None,
                        };
                        // The photos sent stay to be shown until the server
                        // has them; the rest can go.
                        let mut unused = draft.all_photos();
                        if let Some((occurrence, new)) = sent {
                            let photos = draft.local_photos();
                            unused.retain(|p| !photos.contains(p));
                            commands.push(model.forget_sent(&occurrence.uri));
                            model.sent.push(Sent {
                                occurrence,
                                new,
                                photos,
                                misses: 0,
                            });
                            commands.push(model.show_sent(&[], false));
                            commands.push(model.persist_sent());
                            commands.push(Model::check_sent_later(0));
                        }
                        commands.push(Model::delete_photos(unused));
                        // The local copies predate the upload, and editing
                        // one again would send its old fields back.
                        commands.push(model.load_mine());
                        // "Yours" is where the user's own observations are
                        // listed, so show the new one there.
                        if model.observer().is_some() {
                            commands.push(model.reload_explore());
                        }
                    }
                    FileResult::Response { status: 401, .. } => {
                        model.drafts[index].status = DraftStatus::Queued;
                        commands.push(model.sign_out());
                    }
                    FileResult::Response { status, body } => {
                        model.drafts[index].status =
                            DraftStatus::Failed(server_message(status, &body));
                    }
                    FileResult::Unsendable { message } => {
                        model.drafts[index].status = DraftStatus::Failed(message);
                    }
                    // No answer: leave it queued until the connection is
                    // back or the user asks, rather than retrying in a loop.
                    FileResult::Failed { .. } | FileResult::Deleted => {
                        model.drafts[index].status = DraftStatus::Queued;
                        keep_syncing = false;
                    }
                }
                if keep_syncing {
                    commands.push(model.sync());
                }
                commands.push(model.persist_drafts());
                commands.push(render());
                Command::all(commands)
            }
            Event::DraftsLoaded(bytes) => {
                let Some(mut saved) = bytes.and_then(|b| stored_drafts(&b)) else {
                    return Command::done();
                };
                // An upload interrupted by the app closing never reported
                // back, so it has to be sent again.
                for draft in &mut saved {
                    if draft.status == DraftStatus::Uploading {
                        draft.status = DraftStatus::Queued;
                    }
                    // Kept across a relaunch, so as good as saved, whether
                    // or not it was (or was stored before saves were).
                    if draft.saved.is_none() && !draft.deleting {
                        draft.save();
                    }
                }
                saved.retain(|s| !model.drafts.iter().any(|d| d.id == s.id));
                saved.append(&mut model.drafts);
                model.drafts = saved;
                Command::all([model.sync(), render()])
            }

            Event::GotUser(Ok(MeResponse { user: Some(user) })) => {
                model.user = Some(user);
                // "Yours" turned on before the user was known couldn't limit
                // explore to them yet.
                let reload = if model.filters.mine {
                    model.reload_explore()
                } else {
                    Command::done()
                };
                let inat = model.fetch_inat();
                Command::all([model.sync(), reload, inat, render()])
            }
            Event::GotInatAccount { generation, .. } | Event::GotPreferences { generation, .. }
                if generation != model.inat_generation =>
            {
                Command::done()
            }
            Event::GotInatAccount {
                generation,
                result:
                    Ok(InatAccount {
                        enabled: true,
                        login: Some(_),
                    }),
            } => model.get(
                format!("{}/api/user/preferences", model.base_url),
                move |result| Event::GotPreferences { generation, result },
            ),
            // None linked, or a server that doesn't post to iNaturalist.
            Event::GotInatAccount { result: Ok(_), .. } => model.set_inat(Inat::Unlinked),
            Event::GotPreferences {
                result: Ok(preferences),
                ..
            } => model.set_inat(Inat::Linked {
                // Unset, posting is off and needs photos, as on the web.
                crosspost: preferences.crosspost_inaturalist.unwrap_or(false),
                require_photos: preferences
                    .crosspost_inaturalist_require_photos
                    .unwrap_or(true),
            }),
            // What was known stands until a check succeeds.
            Event::GotInatAccount { result: Err(_), .. }
            | Event::GotPreferences { result: Err(_), .. } => Command::done(),
            Event::InatLoaded(bytes) => {
                // A check that has already answered, or a sign-out, wins.
                if model.inat != Inat::Unknown || model.token.is_none() {
                    return Command::done();
                }
                match bytes.and_then(|b| serde_json::from_slice(&b).ok()) {
                    Some(inat) => {
                        model.inat = inat;
                        Command::all([model.sync(), render()])
                    }
                    None => Command::done(),
                }
            }
            Event::GotUser(Ok(MeResponse { user: None }) | Err(ApiError::Unauthorized)) => {
                Command::all([model.sign_out(), render()])
            }
            // Unreachable server: keep the token and try again when online.
            Event::GotUser(Err(_)) => Command::done(),

            Event::SetFilters(filters) => {
                let yours_changed = filters.mine != model.filters.mine;
                model.filters = filters;
                let save = if yours_changed {
                    model.persist_yours()
                } else {
                    Command::done()
                };
                Command::all([save, model.reload_explore()])
            }
            Event::SearchArea(area) => {
                model.area = area;
                model.reload_explore()
            }
            Event::RefreshExplore => model.reload_explore(),
            Event::LoadMoreExplore => {
                let Some(cursor) = model.cursor.clone() else {
                    return Command::done();
                };
                if model.explore_loading || model.area.is_some() || !model.online {
                    return Command::done();
                }
                model.explore_loading = true;
                let url = api::explore_url(
                    &model.base_url,
                    &model.filters,
                    model.observer(),
                    Some(&cursor),
                );
                let generation = model.explore_generation;
                let fetch = model.get(url, move |result| Event::GotExplore {
                    generation,
                    append: true,
                    result,
                });
                Command::all([fetch, render()])
            }
            Event::GotExplore {
                generation,
                append,
                result,
            } => {
                if generation != model.explore_generation {
                    return Command::done();
                }
                model.explore_loading = false;
                let list = match result {
                    Ok(list) => list,
                    Err(error) => {
                        model.explore_error = Some(error.message());
                        return render();
                    }
                };
                let mut occurrences = list.occurrences;
                occurrences.retain(|o| !model.deleted.contains(&o.uri));
                if model.area.is_some() {
                    let observer = model.observer();
                    occurrences.retain(|o| o.matches(&model.filters, observer));
                    model.cursor = None;
                } else {
                    model.cursor = list.cursor;
                }
                let fetched = occurrences.clone();
                if append {
                    model.explore.append(&mut occurrences);
                } else {
                    model.explore = occurrences;
                }
                let shown = model.show_sent(&fetched, false);
                model.explore_loaded = true;
                model.explore_from_cache = false;
                Command::all([shown, model.save_explore_cache(), render()])
            }
            Event::ExploreCacheLoaded(bytes) => {
                let Some(saved) =
                    bytes.and_then(|b| serde_json::from_slice::<OccurrenceList>(&b).ok())
                else {
                    return Command::done();
                };
                // The cache holds everyone's results, not just the user's.
                if model.explore_loaded || model.filters.mine {
                    return Command::done();
                }
                model.explore = saved.occurrences;
                model.explore_from_cache = true;
                render()
            }
            Event::LoadMine => model.load_mine(),
            Event::GotMine(result) => {
                let mut shown = Command::done();
                if let Ok(mut list) = result {
                    list.occurrences.retain(|o| !model.deleted.contains(&o.uri));
                    // Explore can hold older copies of the same occurrences.
                    for shown in &mut model.explore {
                        if let Some(fresh) = list.occurrences.iter().find(|o| o.uri == shown.uri) {
                            shown.clone_from(fresh);
                        }
                    }
                    model.mine = list.occurrences;
                    let fetched = model.mine.clone();
                    shown = model.show_sent(&fetched, true);
                }
                Command::all([shown, render()])
            }
            Event::CheckSent { attempt } => {
                if model.sent.is_empty() {
                    return Command::done();
                }
                Command::all([model.load_mine(), Model::check_sent_later(attempt)])
            }
            Event::SentLoaded(bytes) => {
                let Some(mut saved) =
                    bytes.and_then(|b| serde_json::from_slice::<Vec<Sent>>(&b).ok())
                else {
                    return Command::done();
                };
                saved.retain(|s| {
                    !model
                        .sent
                        .iter()
                        .any(|m| m.occurrence.uri == s.occurrence.uri)
                });
                saved.append(&mut model.sent);
                model.sent = saved;
                let shown = model.show_sent(&[], false);
                Command::all([shown, render()])
            }
            Event::SearchTaxa { query } => {
                let query = query.trim().to_string();
                model.taxon_query.clone_from(&query);
                if query.chars().count() < 2 || !model.online {
                    model.taxon_results.clear();
                    return render();
                }
                model.get(api::taxa_url(&model.base_url, &query), move |result| {
                    Event::GotTaxa { query, result }
                })
            }
            Event::GotTaxa { query, result } => {
                // Answers arrive out of order while the user is typing.
                if query != model.taxon_query {
                    return Command::done();
                }
                // The search can return the same record twice; the shells
                // key their result lists by the record, so repeats have to
                // go. Distinct taxa that share a scientific name stay.
                let results = result.map(|r| r.results).unwrap_or_default();
                model.taxon_results = Vec::with_capacity(results.len());
                for taxon in results {
                    let taxon = taxon.with_loadable_photo();
                    if !model.taxon_results.contains(&taxon) {
                        model.taxon_results.push(taxon);
                    }
                }
                render()
            }
            Event::LoadIdentifications { uri } => {
                Command::all([model.open_identifications(&uri), render()])
            }
            Event::GotIdentifications {
                uri,
                generation,
                result,
            } => model.got_identifications(&uri, generation, result),
            Event::Identify { uri, taxon } => model.identify(&uri, &taxon),
            Event::Agree { uri } => model.agree(&uri),
            Event::ConfirmIdentification { uri } => model.confirm_identification(&uri),
            Event::WithdrawIdentification { uri } => model.withdraw_identification(&uri),
            Event::Identified {
                uri,
                identification,
                result,
            } => model.identified(uri, identification, result),
            Event::IdentificationWithdrawn {
                uri,
                identification_uri,
                result,
            } => model.identification_withdrawn(uri, identification_uri, result),
            Event::CheckIdentifications { uri, attempt } => {
                model.check_identifications(uri, attempt)
            }
            Event::IdentifyPhoto { subject } => model.identify_photo(subject),
            Event::GotVisualId { generation, result } => model.got_visual_id(generation, result),
            Event::SetGridSize(size) => {
                model.grid_size = size;
                let save =
                    KeyValue::set(GRID_SIZE_KEY, serde_json::to_vec(&size).unwrap_or_default())
                        .then_send(|_| Event::Stored);
                Command::all([save, render()])
            }
            Event::GridSizeLoaded(bytes) => {
                let Some(size) = bytes.and_then(|b| serde_json::from_slice(&b).ok()) else {
                    return Command::done();
                };
                model.grid_size = size;
                render()
            }
            Event::SetExploreMode(mode) => {
                model.explore_mode = mode;
                let save = KeyValue::set(
                    EXPLORE_MODE_KEY,
                    serde_json::to_vec(&mode).unwrap_or_default(),
                )
                .then_send(|_| Event::Stored);
                Command::all([save, render()])
            }
            Event::ExploreModeLoaded(bytes) => {
                let Some(mode) = bytes.and_then(|b| serde_json::from_slice(&b).ok()) else {
                    return Command::done();
                };
                model.explore_mode = mode;
                render()
            }
            Event::YoursLoaded(bytes) => {
                let Some(true) = bytes.and_then(|b| serde_json::from_slice(&b).ok()) else {
                    return Command::done();
                };
                // Signed out since it was saved, or already turned on.
                if model.token.is_none() || model.filters.mine {
                    return Command::done();
                }
                model.filters.mine = true;
                if model.explore_from_cache {
                    model.explore.clear();
                    model.explore_from_cache = false;
                }
                // Before the user is known, loading them reloads explore.
                if model.user.is_some() {
                    return model.reload_explore();
                }
                render()
            }
            Event::Stored => Command::done(),
        }
    }

    fn view(&self, model: &Model) -> ViewModel {
        ViewModel {
            user: model.user.clone(),
            signed_in: model.token.is_some(),
            online: model.online,
            drafts: model
                .drafts
                .iter()
                .map(|d| DraftView {
                    id: d.id.clone(),
                    is_edit: d.remote_uri.is_some(),
                    deleting: d.deleting,
                    has_changes: model.has_changes(d),
                    saved: d.saved.is_some(),
                    has_unsaved_changes: model.has_unsaved_changes(d),
                    photos: d
                        .photos
                        .iter()
                        .map(|photo| match photo {
                            Photo::Remote(i) => Photo::Remote(RemoteImage {
                                cid: i.cid.clone(),
                                url: absolute(&model.base_url, &i.url),
                            }),
                            Photo::Local(_) => photo.clone(),
                        })
                        .collect(),
                    latitude: d.latitude,
                    longitude: d.longitude,
                    uncertainty_meters: d.uncertainty_meters,
                    event_date: d.event_date.clone(),
                    remarks: d.remarks.clone(),
                    taxon: d.taxon.clone(),
                    taxon_name_parts: d
                        .taxon
                        .as_ref()
                        .map(|t| name_parts(&t.scientific_name, Some(&t.rank)))
                        .unwrap_or_default(),
                    offers_crosspost: model.inat.crosspost(d).is_some(),
                    crosspost: model.inat.crosspost(d).unwrap_or(false),
                    status: d.status.clone(),
                    can_submit: d.can_submit(),
                    locating: model.locating.contains(&d.id),
                })
                .collect(),
            explore: model
                .explore
                .iter()
                .filter(|o| !model.hidden(&o.uri))
                .map(|o| model.occurrence_view(o))
                .collect(),
            explore_loading: model.explore_loading,
            explore_error: model.explore_error.clone(),
            explore_from_cache: model.explore_from_cache,
            can_load_more: model.cursor.is_some() && model.area.is_none(),
            filters: model.filters.clone(),
            area: model.area,
            grid_size: model.grid_size,
            explore_mode: model.explore_mode,
            mine: model
                .mine
                .iter()
                .filter(|o| !model.hidden(&o.uri))
                .map(|o| model.occurrence_view(o))
                .collect(),
            deleted: model
                .deleted
                .iter()
                .cloned()
                .chain(
                    model
                        .drafts
                        .iter()
                        .filter(|d| d.deleting)
                        .filter_map(|d| d.remote_uri.clone()),
                )
                .collect(),
            taxon_results: model
                .taxon_results
                .iter()
                .map(|taxon| TaxonResult {
                    taxon: taxon.clone(),
                    name_parts: name_parts(&taxon.scientific_name, Some(&taxon.rank)),
                })
                .collect(),
            identifications: model
                .details
                .iter()
                .map(|d| model.identifications_view(d))
                .collect(),
            visual_id: model.visual_id.clone(),
        }
    }
}
