//! Scientific names split into what is set in italics and what is set
//! upright, as the codes of nomenclature have it: the genus and the epithets
//! in italics, and the words between them that say a rank, the hybrid sign,
//! qualifiers, and cultivar names upright.

use facet::Facet;
use serde::{Deserialize, Serialize};

/// A run of a scientific name set in one style.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NamePart {
    pub text: String,
    pub italic: bool,
}

/// Ranks whose names are set in italics: genus and below.
const ITALIC_RANKS: &[&str] = &[
    "genus",
    "subgenus",
    "section",
    "subsection",
    "series",
    "subseries",
    "species",
    "subspecies",
    "variety",
    "subvariety",
    "form",
    "subform",
];

/// Ranks above genus, whose names are set upright. A name of any other
/// rank, one these lists don't know, goes by its words as one of no rank.
const UPRIGHT_RANKS: &[&str] = &[
    "domain",
    "superkingdom",
    "kingdom",
    "subkingdom",
    "infrakingdom",
    "superphylum",
    "phylum",
    "subphylum",
    "infraphylum",
    "superdivision",
    "division",
    "subdivision",
    "infradivision",
    "superclass",
    "class",
    "subclass",
    "infraclass",
    "subterclass",
    "parvclass",
    "superlegion",
    "legion",
    "sublegion",
    "infralegion",
    "supercohort",
    "cohort",
    "subcohort",
    "infracohort",
    "magnorder",
    "superorder",
    "grandorder",
    "order",
    "suborder",
    "infraorder",
    "parvorder",
    "zoosection",
    "zoosubsection",
    "superfamily",
    "epifamily",
    "family",
    "subfamily",
    "infrafamily",
    "supertribe",
    "tribe",
    "subtribe",
    "infratribe",
];

/// Words within a name that say a rank, mark a hybrid, or qualify the name,
/// which stay upright.
const UPRIGHT_WORDS: &[&str] = &[
    "subg.",
    "subgen.",
    "sect.",
    "subsect.",
    "ser.",
    "subser.",
    "agg.",
    "subsp.",
    "ssp.",
    "nothosubsp.",
    "var.",
    "nothovar.",
    "subvar.",
    "f.",
    "fo.",
    "forma",
    "nothof.",
    "subf.",
    "cv.",
    "cf.",
    "aff.",
    "sp.",
    "spp.",
    "×",
    "x",
];

/// `name`, of `rank` if known, in the runs it is set in, its words one space
/// apart. Without a rank, or with an empty or unfamiliar one, a name of two
/// words or more is taken to be of a species or below, and a single word,
/// which could be a family as well as a genus, is set upright.
pub fn name_parts(name: &str, rank: Option<&str>) -> Vec<NamePart> {
    let words: Vec<&str> = name.split_whitespace().collect();
    let rank = rank.unwrap_or_default().to_ascii_lowercase();
    let italic_name = if ITALIC_RANKS.contains(&rank.as_str()) {
        true
    } else if UPRIGHT_RANKS.contains(&rank.as_str()) {
        false
    } else {
        words.len() > 1
    };
    let mut parts = vec![];
    let mut in_cultivar = false;
    for (i, word) in words.into_iter().enumerate() {
        // The hybrid sign may be written against the genus, as in ×Chitalpa.
        let (sign, word) = match word.strip_prefix('×') {
            Some(rest) if !rest.is_empty() => (Some("×"), rest),
            _ => (None, word),
        };
        // A cultivar name, in single quotes, may be more than one word.
        let cultivar = in_cultivar || word.starts_with('\'');
        in_cultivar = cultivar && !(word.ends_with('\'') && word.len() > 1);
        let italic = italic_name && !cultivar && !UPRIGHT_WORDS.contains(&word);
        if i > 0 {
            // Italic only between italic words.
            let after_italic = parts.last().is_some_and(|p: &NamePart| p.italic);
            push(&mut parts, " ", after_italic && sign.is_none() && italic);
        }
        if let Some(sign) = sign {
            push(&mut parts, sign, false);
        }
        push(&mut parts, word, italic);
    }
    parts
}

/// Add `text` to the last run if it's in the same style, else start one.
fn push(parts: &mut Vec<NamePart>, text: &str, italic: bool) {
    match parts.last_mut() {
        Some(last) if last.italic == italic => last.text.push_str(text),
        _ => parts.push(NamePart {
            text: text.into(),
            italic,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts as `(text, italic)`.
    fn parts(name: &str, rank: Option<&str>) -> Vec<(String, bool)> {
        name_parts(name, rank)
            .into_iter()
            .map(|p| (p.text, p.italic))
            .collect()
    }

    fn italic(text: &str) -> (String, bool) {
        (text.into(), true)
    }

    fn upright(text: &str) -> (String, bool) {
        (text.into(), false)
    }

    #[test]
    fn a_genus_and_a_species_are_italic() {
        assert_eq!(parts("Quercus", Some("genus")), vec![italic("Quercus")]);
        assert_eq!(
            parts("Quercus agrifolia", Some("species")),
            vec![italic("Quercus agrifolia")]
        );
    }

    #[test]
    fn a_name_above_genus_is_upright() {
        assert_eq!(parts("Fagaceae", Some("family")), vec![upright("Fagaceae")]);
        assert_eq!(parts("Plantae", Some("kingdom")), vec![upright("Plantae")]);
    }

    #[test]
    fn a_rank_not_known_to_be_above_genus_goes_by_the_name() {
        assert_eq!(
            parts("Rosa 'Peace'", Some("cultivar")),
            vec![italic("Rosa"), upright(" 'Peace'")]
        );
        assert_eq!(
            parts("Rubus fruticosus agg.", Some("species_aggregate")),
            vec![italic("Rubus fruticosus"), upright(" agg.")]
        );
        assert_eq!(
            parts("Quercus agrifolia", Some("unranked")),
            vec![italic("Quercus agrifolia")]
        );
        assert_eq!(
            parts("Rosaceae", Some("unranked")),
            vec![upright("Rosaceae")]
        );
        assert_eq!(
            parts("Rosoideae", Some("subfamily")),
            vec![upright("Rosoideae")]
        );
        assert_eq!(parts("Roseae", Some("tribe")), vec![upright("Roseae")]);
    }

    #[test]
    fn the_rank_is_read_in_any_case() {
        assert_eq!(parts("Quercus", Some("GENUS")), vec![italic("Quercus")]);
    }

    #[test]
    fn a_word_saying_an_infraspecific_rank_is_upright() {
        assert_eq!(
            parts("Quercus agrifolia var. oxyadenia", Some("variety")),
            vec![
                italic("Quercus agrifolia"),
                upright(" var. "),
                italic("oxyadenia")
            ]
        );
        assert_eq!(
            parts("Calochortus albus subsp. rubellus", Some("subspecies")),
            vec![
                italic("Calochortus albus"),
                upright(" subsp. "),
                italic("rubellus")
            ]
        );
        assert_eq!(
            parts("Ceanothus thyrsiflorus f. repens", Some("form")),
            vec![
                italic("Ceanothus thyrsiflorus"),
                upright(" f. "),
                italic("repens")
            ]
        );
    }

    #[test]
    fn a_word_saying_a_rank_within_a_genus_is_upright() {
        assert_eq!(
            parts("Quercus sect. Lobatae", Some("section")),
            vec![italic("Quercus"), upright(" sect. "), italic("Lobatae")]
        );
    }

    #[test]
    fn the_hybrid_sign_is_upright() {
        assert_eq!(
            parts("Quercus × macdonaldii", Some("species")),
            vec![italic("Quercus"), upright(" × "), italic("macdonaldii")]
        );
        assert_eq!(
            parts("Mentha x piperita", Some("species")),
            vec![italic("Mentha"), upright(" x "), italic("piperita")]
        );
        assert_eq!(
            parts("×Chitalpa tashkentensis", Some("species")),
            vec![upright("×"), italic("Chitalpa tashkentensis")]
        );
    }

    #[test]
    fn qualifiers_and_cultivar_names_are_upright() {
        assert_eq!(
            parts("Quercus cf. agrifolia", Some("species")),
            vec![italic("Quercus"), upright(" cf. "), italic("agrifolia")]
        );
        assert_eq!(
            parts("Quercus sp.", Some("genus")),
            vec![italic("Quercus"), upright(" sp.")]
        );
        assert_eq!(
            parts("Rosa 'Peace'", Some("species")),
            vec![italic("Rosa"), upright(" 'Peace'")]
        );
        assert_eq!(
            parts("Photinia × fraseri 'Red Robin'", Some("species")),
            vec![
                italic("Photinia"),
                upright(" × "),
                italic("fraseri"),
                upright(" 'Red Robin'")
            ]
        );
    }

    #[test]
    fn without_a_rank_a_name_of_two_words_or_more_is_italic() {
        assert_eq!(
            parts("Quercus agrifolia", None),
            vec![italic("Quercus agrifolia")]
        );
        assert_eq!(
            parts("Quercus agrifolia var. oxyadenia", None),
            vec![
                italic("Quercus agrifolia"),
                upright(" var. "),
                italic("oxyadenia")
            ]
        );
        // A genus can't be told from a family by its name alone.
        assert_eq!(parts("Quercus", None), vec![upright("Quercus")]);
        assert_eq!(
            parts("Quercus agrifolia", Some("")),
            vec![italic("Quercus agrifolia")]
        );
    }

    #[test]
    fn spacing_is_kept_as_one_space_between_words() {
        assert_eq!(
            parts("  Quercus   agrifolia ", Some("species")),
            vec![italic("Quercus agrifolia")]
        );
        assert_eq!(parts("", Some("species")), vec![]);
    }
}
