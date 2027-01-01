//! The identifications of the occurrences the user looks at: loading them,
//! and adding, confirming, and withdrawing the user's own.
//!
//! The server indexes an identification a moment after saving it, so what the
//! user does shows at once, and is looked for until the server lists it.

use crux_core::{Command, render::render};
use crux_http::HttpError;
use facet::Facet;
use serde::{Deserialize, Serialize};

use crate::{
    api::{self, Identification, Occurrence, OccurrenceDetail, SavedRecord, Taxonomy},
    app::{ApiError, ApiResult, Effect, Event, Http, Model, api_error, api_result},
    capabilities::delay,
    model::TaxonPick,
    names::{NamePart, name_parts},
};

/// How many occurrences' identifications are kept, the latest looked at, so
/// that the view doesn't grow with every one.
const KEPT: usize = 20;
/// How often, after a change, to check whether the server has indexed it.
const CHECKS: u32 = 5;

/// What the user can do to an occurrence's identifications.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum IdentificationAction {
    Identify,
    Agree,
    Confirm,
    Withdraw,
}

/// The identifications of one occurrence.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IdentificationsView {
    /// The occurrence's.
    pub uri: String,
    /// Oldest first.
    pub identifications: Vec<IdentificationView>,
    /// They haven't loaded yet, so the list is empty but may not stay so.
    pub loading: bool,
    /// Why they couldn't be loaded.
    pub error: Option<String>,
    /// The user can identify it as what it is shown as, not having
    /// identified it yet.
    pub can_agree: bool,
    /// The user has an identification to withdraw.
    pub can_withdraw: bool,
    /// What the user has asked for that the server hasn't answered. Nothing
    /// else can be asked for until it has.
    pub acting: Option<IdentificationAction>,
    /// Why the last thing the user asked for couldn't be done.
    pub action_error: Option<String>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IdentificationView {
    pub uri: String,
    /// Who made it: their name, else their handle.
    pub identifier: String,
    pub identifier_avatar: Option<String>,
    pub scientific_name: String,
    /// The scientific name in the styles it is set in.
    pub name_parts: Vec<NamePart>,
    /// As the server sends it ("species").
    pub rank: Option<String>,
    /// When it was made, or `None` for one made just now.
    pub date: Option<String>,
    pub is_mine: bool,
    /// The first by the occurrence's observer.
    pub is_observers: bool,
    /// Whoever made it has made another since, which stands in its place.
    pub is_superseded: bool,
    /// What the observer has changed since that it was based on, as a
    /// sentence, unless it is superseded.
    pub changed: Option<String>,
    /// It is the user's, and they can say it still stands after the change.
    pub can_confirm: bool,
}

/// An occurrence's identifications, as far as they are known.
#[derive(Debug)]
pub(crate) struct Detail {
    uri: String,
    /// The occurrence as it loaded with them; `None` until they have.
    occurrence: Option<Occurrence>,
    /// As the server lists them, but oldest first.
    listed: Vec<Identification>,
    /// The user's, posted but not yet listed.
    added: Vec<Identification>,
    /// URIs of those the user has withdrawn, left out of what the server
    /// lists until it has indexed that.
    withdrawn: Vec<String>,
    loading: bool,
    error: Option<String>,
    generation: u32,
    acting: Option<IdentificationAction>,
    action_error: Option<String>,
}

impl Detail {
    fn new(uri: &str) -> Self {
        Self {
            uri: uri.into(),
            occurrence: None,
            listed: vec![],
            added: vec![],
            withdrawn: vec![],
            loading: false,
            error: None,
            generation: 0,
            acting: None,
            action_error: None,
        }
    }

    /// Those to show, oldest first.
    fn identifications(&self) -> impl DoubleEndedIterator<Item = &Identification> {
        self.listed
            .iter()
            .chain(&self.added)
            .filter(|i| !self.withdrawn.contains(&i.uri))
    }

    /// The one by `did` that stands.
    fn latest_by(&self, did: &str) -> Option<&Identification> {
        self.identifications()
            .rev()
            .find(|i| i.identifier.did == did)
    }

    /// Whether the server lists everything the user has done.
    fn is_settled(&self) -> bool {
        self.added.is_empty() && !self.listed.iter().any(|i| self.withdrawn.contains(&i.uri))
    }

    fn list(&mut self, fetched: OccurrenceDetail) {
        self.listed = fetched.identifications;
        self.listed.reverse();
        self.added
            .retain(|a| !self.listed.iter().any(|i| i.uri == a.uri));
        self.occurrence = Some(fetched.occurrence);
    }
}

impl Identification {
    fn taxon(&self) -> TaxonPick {
        TaxonPick {
            scientific_name: self.scientific_name.clone(),
            common_name: None,
            rank: self.taxon_rank.clone().unwrap_or_default(),
            kingdom: self.kingdom.clone(),
            taxon_id: self.taxon_id.clone(),
            photo_url: None,
        }
    }

    /// What has changed since, as a sentence.
    fn changed(&self) -> Option<String> {
        let words: Vec<&str> = self
            .changed_since_id
            .iter()
            .flatten()
            .map(|field| match field.as_str() {
                "eventDate" => "date",
                "location" => "location",
                "organismQuantity" => "quantity",
                "photos" => "photos",
                _ => "details",
            })
            .collect();
        let list = match words.as_slice() {
            [] => return None,
            [one] => (*one).to_string(),
            [one, other] => format!("{one} and {other}"),
            [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
        };
        Some(format!("{} changed after this ID", capitalized(&list)))
    }
}

/// With its first letter, which has to be ASCII, in upper case.
fn capitalized(text: &str) -> String {
    let mut text = text.to_string();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

impl Model {
    pub(crate) fn detail(&self, uri: &str) -> Option<&Detail> {
        self.details.iter().find(|d| d.uri == uri)
    }

    fn detail_mut(&mut self, uri: &str) -> Option<&mut Detail> {
        self.details.iter_mut().find(|d| d.uri == uri)
    }

    /// The occurrence at `uri` as it was last loaded or sent. A detail
    /// replaces the lists' copies when it loads, so theirs are as new.
    pub(crate) fn latest_copy(&self, uri: &str) -> Option<&Occurrence> {
        self.mine
            .iter()
            .chain(&self.explore)
            .find(|o| o.uri == uri)
            .or_else(|| self.detail(uri)?.occurrence.as_ref())
    }

    /// Load the identifications of the occurrence at `uri`, and keep them
    /// among the latest looked at.
    pub(crate) fn open_identifications(&mut self, uri: &str) -> Command<Effect, Event> {
        let detail = match self.details.iter().position(|d| d.uri == uri) {
            Some(index) => self.details.remove(index),
            None => Detail::new(uri),
        };
        self.details.push(detail);
        if self.details.len() > KEPT {
            self.details.remove(0);
        }
        self.load_identifications(uri)
    }

    pub(crate) fn load_identifications(&mut self, uri: &str) -> Command<Effect, Event> {
        self.detail_generation += 1;
        let generation = self.detail_generation;
        let online = self.online;
        let Some(detail) = self.detail_mut(uri) else {
            return Command::done();
        };
        if !online {
            if detail.occurrence.is_none() {
                detail.error = Some(ApiError::Network(String::new()).message());
            }
            return Command::done();
        }
        detail.generation = generation;
        detail.loading = true;
        detail.error = None;
        let mut request = Http::get(api::occurrence_url(&self.base_url, uri));
        if let Some(token) = &self.token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let uri = uri.to_string();
        request
            .expect_json::<OccurrenceDetail>()
            .build()
            .map(|result| match result {
                Err(HttpError::Http { code: 404, .. }) => Ok(None),
                result => api_result(result).map(|detail| Some(Box::new(detail))),
            })
            .then_send(move |result| Event::GotIdentifications {
                uri,
                generation,
                result,
            })
    }

    /// Load those that couldn't be.
    pub(crate) fn load_missing_identifications(&mut self) -> Command<Effect, Event> {
        let missing: Vec<String> = self
            .details
            .iter()
            .filter(|d| d.error.is_some())
            .map(|d| d.uri.clone())
            .collect();
        Command::all(
            missing
                .iter()
                .map(|uri| self.load_identifications(uri))
                .collect::<Vec<_>>(),
        )
    }

    pub(crate) fn got_identifications(
        &mut self,
        uri: &str,
        generation: u32,
        result: ApiResult<Option<Box<OccurrenceDetail>>>,
    ) -> Command<Effect, Event> {
        let unindexed = self.sent.iter().any(|s| s.new && s.occurrence.uri == uri);
        let Some(detail) = self.detail_mut(uri).filter(|d| d.generation == generation) else {
            return Command::done();
        };
        detail.loading = false;
        let fetched = match result {
            Ok(Some(fetched)) => fetched,
            // Just sent, so it loads once the server has indexed it.
            Ok(None) if unindexed => {
                detail.loading = true;
                return render();
            }
            // What had loaded stands.
            _ if detail.occurrence.is_some() => return render(),
            Ok(None) => {
                detail.error = Some("This observation is no longer on observ.ing.".into());
                return render();
            }
            Err(error) => {
                detail.error = Some(error.message());
                return render();
            }
        };
        let fresh = fetched.occurrence.clone();
        detail.list(*fetched);
        for shown in self.mine.iter_mut().chain(&mut self.explore) {
            if shown.uri == fresh.uri {
                shown.clone_from(&fresh);
            }
        }
        // Unless the user has edited it and the server hasn't indexed that.
        Command::all([self.show_sent(&[fresh], false), render()])
    }

    /// What the user would agree with: the name the occurrence is shown
    /// under, if the server gave it that name and they haven't identified it
    /// themselves.
    fn agreeable(&self, detail: &Detail) -> Option<&Taxonomy> {
        let user = self.user.as_ref()?;
        detail.occurrence.as_ref()?;
        if detail.latest_by(&user.did).is_some() {
            return None;
        }
        let occurrence = self.latest_copy(&detail.uri)?;
        let taxonomy = occurrence.effective_taxonomy.as_ref()?;
        // Names from the user's own edit, which the server doesn't have yet.
        if self.sent.iter().any(|s| s.occurrence.uri == detail.uri)
            || self
                .with_saved_edit(occurrence)
                .is_some_and(|(edited, ..)| edited.effective_taxonomy.as_ref() != Some(taxonomy))
        {
            return None;
        }
        Some(taxonomy)
    }

    pub(crate) fn identify(&mut self, uri: &str, taxon: &TaxonPick) -> Command<Effect, Event> {
        self.post_identification(uri, taxon, IdentificationAction::Identify)
    }

    pub(crate) fn agree(&mut self, uri: &str) -> Command<Effect, Event> {
        let Some(taxon) = self
            .detail(uri)
            .and_then(|d| self.agreeable(d))
            .map(Taxonomy::taxon)
        else {
            return Command::done();
        };
        self.post_identification(uri, &taxon, IdentificationAction::Agree)
    }

    pub(crate) fn confirm_identification(&mut self, uri: &str) -> Command<Effect, Event> {
        let Some(taxon) = self.my_latest(uri).map(Identification::taxon) else {
            return Command::done();
        };
        self.post_identification(uri, &taxon, IdentificationAction::Confirm)
    }

    fn my_latest(&self, uri: &str) -> Option<&Identification> {
        self.detail(uri)?.latest_by(&self.user.as_ref()?.did)
    }

    /// Start on `action`, unless another is still to be answered.
    fn start(&mut self, uri: &str, action: IdentificationAction) -> bool {
        let Some(detail) = self.detail_mut(uri).filter(|d| d.acting.is_none()) else {
            return false;
        };
        detail.acting = Some(action);
        detail.action_error = None;
        true
    }

    fn post_identification(
        &mut self,
        uri: &str,
        taxon: &TaxonPick,
        action: IdentificationAction,
    ) -> Command<Effect, Event> {
        let (Some(token), Some(user)) = (self.token.clone(), &self.user) else {
            return Command::done();
        };
        let Some(cid) = self.latest_copy(uri).and_then(|o| o.cid.clone()) else {
            return Command::done();
        };
        let identification = Identification {
            uri: String::new(),
            scientific_name: taxon.scientific_name.clone(),
            taxon_rank: Some(taxon.rank.clone()).filter(|r| !r.is_empty()),
            kingdom: taxon.kingdom.clone(),
            taxon_id: taxon.taxon_id.clone(),
            date_identified: None,
            identifier: user.into(),
            changed_since_id: None,
        };
        if !self.start(uri, action) {
            return Command::done();
        }
        let request = Http::post(format!("{}/api/identifications", self.base_url))
            .header("authorization", format!("Bearer {token}"))
            .body_json(&api::identification_body(uri, &cid, taxon))
            .expect("a JSON value serializes")
            .expect_json::<SavedRecord>()
            .build()
            .map(api_result);
        let uri = uri.to_string();
        Command::all([
            request.then_send(move |result| Event::Identified {
                uri,
                identification,
                result,
            }),
            render(),
        ])
    }

    pub(crate) fn identified(
        &mut self,
        uri: String,
        mut identification: Identification,
        result: ApiResult<SavedRecord>,
    ) -> Command<Effect, Event> {
        self.finish(uri, result, |detail, saved| {
            // Without its URI it couldn't be told from the server's copy.
            if let Some(uri) = saved.uri {
                identification.uri = uri;
                detail.added.push(identification);
            }
        })
    }

    pub(crate) fn withdraw_identification(&mut self, uri: &str) -> Command<Effect, Event> {
        let Some(token) = self.token.clone() else {
            return Command::done();
        };
        let Some(identification_uri) = self.my_latest(uri).map(|i| i.uri.clone()) else {
            return Command::done();
        };
        if !self.start(uri, IdentificationAction::Withdraw) {
            return Command::done();
        }
        let request = Http::delete(api::identification_url(&self.base_url, &identification_uri))
            .header("authorization", format!("Bearer {token}"))
            .build()
            .map(|result| result.map(|_| ()).map_err(api_error));
        let uri = uri.to_string();
        Command::all([
            request.then_send(move |result| Event::IdentificationWithdrawn {
                uri,
                identification_uri,
                result,
            }),
            render(),
        ])
    }

    pub(crate) fn identification_withdrawn(
        &mut self,
        uri: String,
        identification_uri: String,
        result: ApiResult<()>,
    ) -> Command<Effect, Event> {
        self.finish(uri, result, |detail, ()| {
            detail.added.retain(|i| i.uri != identification_uri);
            detail.withdrawn.push(identification_uri);
        })
    }

    /// Show what came of an action: what `done` makes of its answer, or why
    /// there was none.
    fn finish<T>(
        &mut self,
        uri: String,
        result: ApiResult<T>,
        done: impl FnOnce(&mut Detail, T),
    ) -> Command<Effect, Event> {
        let signed_out = matches!(result, Err(ApiError::Unauthorized));
        let mut check = Command::done();
        if let Some(detail) = self.detail_mut(&uri) {
            detail.acting = None;
            match result {
                Ok(answer) => {
                    done(detail, answer);
                    check = Self::check_identifications_later(uri, 0);
                }
                Err(error) => detail.action_error = Some(error.message()),
            }
        }
        if signed_out {
            return Command::all([self.sign_out(), render()]);
        }
        Command::all([check, render()])
    }

    /// Load them again, after a wait, to see whether the server has indexed
    /// what the user did: `attempt` is how many checks have been made.
    pub(crate) fn check_identifications_later(uri: String, attempt: u32) -> Command<Effect, Event> {
        // 1, 2, 4, 8 and 16 seconds apart.
        delay(1000 << attempt).then_send(move |_| Event::CheckIdentifications {
            uri,
            attempt: attempt + 1,
        })
    }

    pub(crate) fn check_identifications(
        &mut self,
        uri: String,
        attempt: u32,
    ) -> Command<Effect, Event> {
        let Some(detail) = self.detail(&uri) else {
            return Command::done();
        };
        // Once the last check has found it, this one is for the name the
        // server settles on, which follows the identification.
        let again = !detail.is_settled() && attempt < CHECKS;
        let load = self.load_identifications(&uri);
        if !again {
            return load;
        }
        Command::all([load, Self::check_identifications_later(uri, attempt)])
    }

    pub(crate) fn identifications_view(&self, detail: &Detail) -> IdentificationsView {
        let me = self.user.as_ref().map(|u| u.did.as_str());
        let observer = self
            .latest_copy(&detail.uri)
            .map(|o| o.observer.did.as_str());
        let shown: Vec<&Identification> = detail.identifications().collect();
        let observers = shown
            .iter()
            .position(|i| Some(i.identifier.did.as_str()) == observer);
        let identifications = shown
            .iter()
            .enumerate()
            .map(|(n, i)| {
                let did = i.identifier.did.as_str();
                let is_mine = me == Some(did);
                let is_superseded = shown[n + 1..].iter().any(|i| i.identifier.did == did);
                let changed = i.changed().filter(|_| !is_superseded);
                IdentificationView {
                    uri: i.uri.clone(),
                    identifier: i.identifier.name().to_string(),
                    identifier_avatar: i.identifier.avatar.clone(),
                    scientific_name: i.scientific_name.clone(),
                    name_parts: name_parts(&i.scientific_name, i.taxon_rank.as_deref()),
                    rank: i.taxon_rank.clone(),
                    date: i.date_identified.clone(),
                    is_mine,
                    is_observers: observers == Some(n),
                    is_superseded,
                    can_confirm: is_mine && changed.is_some(),
                    changed,
                }
            })
            .collect();
        IdentificationsView {
            uri: detail.uri.clone(),
            identifications,
            loading: detail.loading && detail.occurrence.is_none(),
            error: detail.error.clone(),
            can_agree: self.agreeable(detail).is_some(),
            can_withdraw: self.my_latest(&detail.uri).is_some(),
            acting: detail.acting,
            action_error: detail.action_error.clone(),
        }
    }
}
