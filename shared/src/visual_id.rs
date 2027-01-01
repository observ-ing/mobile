//! Visual ID: the server's model's suggestions of what is in a photo.

use crux_core::{Command, render::render};
use facet::Facet;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    api::{RankFallback, SpeciesId, SpeciesSuggestion},
    app::{ApiError, Effect, Event, Model, absolute, server_message},
    capabilities::{FileOperation, FileResult, file_request},
    model::{Photo, TaxonPick},
    names::{NamePart, name_parts},
};

/// How many species to ask for.
const LIMIT: u32 = 5;
/// The longest side of the photo sent, which is as much as the model uses.
const MAX_PIXELS: u32 = 1024;

/// Whose first photo to identify.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum VisualIdSubject {
    /// An occurrence's, by its URI.
    Occurrence(String),
    /// A draft's, by its id.
    Draft(String),
}

/// What the model makes of a photo.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct VisualIdView {
    pub loading: bool,
    pub error: Option<String>,
    /// A taxon broader than species, when the model is surer of it than of
    /// any of the species.
    pub broader: Option<TaxonSuggestion>,
    /// Species, the most alike first.
    pub suggestions: Vec<TaxonSuggestion>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TaxonSuggestion {
    pub taxon: TaxonPick,
    /// The scientific name in the styles it is set in.
    pub name_parts: Vec<NamePart>,
    /// How good a match it is, in words.
    pub score: String,
}

impl TaxonSuggestion {
    fn new(taxon: TaxonPick, score: String) -> Self {
        let taxon = taxon.with_loadable_photo();
        Self {
            name_parts: name_parts(&taxon.scientific_name, Some(&taxon.rank)),
            taxon,
            score,
        }
    }
}

fn percent(confidence: f64) -> String {
    format!("{:.0}%", confidence * 100.0)
}

impl From<SpeciesSuggestion> for TaxonSuggestion {
    fn from(species: SpeciesSuggestion) -> Self {
        let mut score = percent(species.confidence);
        if species.in_range == Some(false) {
            score.push_str(" · out of range");
        }
        let mut taxon = species.taxon_match.unwrap_or(TaxonPick {
            scientific_name: species.scientific_name,
            common_name: None,
            rank: "species".into(),
            kingdom: None,
            taxon_id: None,
            photo_url: None,
        });
        taxon.common_name = taxon.common_name.or(species.common_name);
        taxon.kingdom = taxon.kingdom.or(species.kingdom);
        Self::new(taxon, score)
    }
}

impl From<RankFallback> for TaxonSuggestion {
    fn from(broader: RankFallback) -> Self {
        let score = format!("{} likely", percent(broader.confidence));
        // Only the ranks above its own are given, so a kingdom is its own.
        let kingdom = broader
            .kingdom
            .or_else(|| (broader.rank == "kingdom").then(|| broader.scientific_name.clone()));
        let mut taxon = broader.taxon_match.unwrap_or(TaxonPick {
            scientific_name: broader.scientific_name,
            common_name: None,
            rank: broader.rank,
            kingdom: None,
            taxon_id: None,
            photo_url: None,
        });
        taxon.common_name = broader.common_name.or(taxon.common_name);
        taxon.kingdom = taxon.kingdom.or(kingdom);
        Self::new(taxon, score)
    }
}

impl Model {
    /// The URL of the subject's first photo, and where it was taken.
    fn first_photo(&self, subject: &VisualIdSubject) -> Option<(String, Option<(f64, f64)>)> {
        match subject {
            VisualIdSubject::Occurrence(uri) => {
                let shown = self.occurrence_view(self.latest_copy(uri)?);
                let url = shown.image_urls.first()?.clone();
                Some((url, shown.latitude.zip(shown.longitude)))
            }
            VisualIdSubject::Draft(id) => {
                let draft = self.drafts.iter().find(|d| d.id == *id)?;
                let url = match draft.photos.first()? {
                    Photo::Remote(image) => absolute(&self.base_url, &image.url),
                    Photo::Local(path) => format!("{}/{path}", self.photos_url),
                };
                Some((url, draft.latitude.zip(draft.longitude)))
            }
        }
    }

    pub(crate) fn identify_photo(
        &mut self,
        subject: Option<VisualIdSubject>,
    ) -> Command<Effect, Event> {
        self.visual_id_generation += 1;
        self.visual_id = None;
        let Some((token, (photo_url, place))) = self
            .token
            .clone()
            .zip(subject.and_then(|s| self.first_photo(&s)))
        else {
            return render();
        };
        if !self.online {
            self.visual_id = Some(VisualIdView {
                error: Some(ApiError::Network(String::new()).message()),
                ..VisualIdView::default()
            });
            return render();
        }
        self.visual_id = Some(VisualIdView {
            loading: true,
            ..VisualIdView::default()
        });
        let mut body = json!({"limit": LIMIT});
        if let Some((latitude, longitude)) = place {
            body["latitude"] = json!(latitude);
            body["longitude"] = json!(longitude);
        }
        let generation = self.visual_id_generation;
        let request = file_request(FileOperation::SubmitPhoto {
            url: format!("{}/api/species-id", self.base_url),
            token,
            json: body.to_string(),
            photo_url,
            max_pixels: MAX_PIXELS,
        });
        Command::all([
            request.then_send(move |result| Event::GotVisualId { generation, result }),
            render(),
        ])
    }

    pub(crate) fn got_visual_id(
        &mut self,
        generation: u32,
        result: FileResult,
    ) -> Command<Effect, Event> {
        // Asked about another photo since, or let go of.
        if generation != self.visual_id_generation {
            return Command::done();
        }
        let answer = match result {
            FileResult::Response { status: 401, .. } => Err(ApiError::Unauthorized),
            FileResult::Response { status, body } if (200..300).contains(&status) => {
                serde_json::from_str::<SpeciesId>(&body)
                    .map_err(|e| ApiError::Server(e.to_string()))
            }
            FileResult::Response { status, body } => {
                Err(ApiError::Server(server_message(status, &body)))
            }
            FileResult::Unsendable { message } => Err(ApiError::Server(message)),
            FileResult::Failed { message } => Err(ApiError::Network(message)),
            FileResult::Deleted => Err(ApiError::Network(String::new())),
        };
        let sign_out = if answer.as_ref().err() == Some(&ApiError::Unauthorized) {
            self.sign_out()
        } else {
            Command::done()
        };
        self.visual_id = Some(match answer {
            Ok(answer) => VisualIdView {
                broader: answer.fallback.map(Into::into),
                suggestions: answer.suggestions.into_iter().map(Into::into).collect(),
                ..VisualIdView::default()
            },
            Err(error) => VisualIdView {
                error: Some(error.message()),
                ..VisualIdView::default()
            },
        });
        Command::all([sign_out, render()])
    }
}
