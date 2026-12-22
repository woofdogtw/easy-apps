//! What the languages offer: parts of speech and word forms. The keys are those of the database,
//! and of the texts.

use serde::{Deserialize, Serialize};

/// The language of a whole book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ja")]
    Japanese,
    Other,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::Japanese, Self::Other];

    pub fn key(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Japanese => "ja",
            Self::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    /// The parts of speech, in the order of the list.
    pub fn classes(self) -> &'static [&'static str] {
        match self {
            Self::English => &[
                "noun",
                "verb",
                "adjective",
                "adverb",
                "pronoun",
                "preposition",
                "conjunction",
                "interjection",
                "other",
            ],
            Self::Japanese => &[
                "noun",
                "verb",
                "i-adj",
                "na-adj",
                "adverb",
                "particle",
                "aux-verb",
                "conjunction",
                "other",
            ],
            Self::Other => &["noun", "verb", "adjective", "adverb", "other"],
        }
    }

    /// The forms that a part of speech has. The form of the word itself is not listed.
    pub fn forms(self, class: &str) -> &'static [&'static str] {
        match (self, class) {
            (Self::English, "verb") => &["past_tense", "past_participle", "gerund"],
            (Self::English, "noun") => &["plural"],
            (Self::English, "adjective") => &["comparative", "superlative"],
            (Self::Japanese, "verb") => &["masu_form", "te_form", "nai_form", PAIR],
            (Self::Japanese, "i-adj") => &["te_form", "negative", "past"],
            (Self::Japanese, "na-adj") => &["te_form", "negative"],
            _ => &[],
        }
    }

    /// The form that is worth a column in the list.
    pub fn companion(self, class: &str) -> Option<&'static str> {
        match (self, class) {
            (Self::English, "verb") => Some("past_tense"),
            (Self::English, "noun") => Some("plural"),
            (Self::English, "adjective") => Some("comparative"),
            (Self::Japanese, "verb") => Some(PAIR),
            (Self::Japanese, "i-adj" | "na-adj") => Some("negative"),
            _ => None,
        }
    }

    /// Whether words of this class are transitive or not, and belong to a verb group.
    pub fn has_verb_types(self, class: &str) -> bool {
        self == Self::Japanese && class == "verb"
    }
}

/// The verb with the same meaning but the other transitivity. It is stored like a form.
pub const PAIR: &str = "transitive_pair";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transitivity {
    Intransitive,
    Transitive,
    Both,
}

impl Transitivity {
    pub const ALL: [Self; 3] = [Self::Intransitive, Self::Transitive, Self::Both];

    pub fn key(self) -> &'static str {
        match self {
            Self::Intransitive => "intransitive",
            Self::Transitive => "transitive",
            Self::Both => "ambitransitive",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    /// What the other verb of a pair is.
    pub fn opposite(self) -> Option<Self> {
        match self {
            Self::Intransitive => Some(Self::Transitive),
            Self::Transitive => Some(Self::Intransitive),
            Self::Both => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VerbGroup {
    Godan,
    Ichidan,
    Irregular,
}

impl VerbGroup {
    pub const ALL: [Self; 3] = [Self::Godan, Self::Ichidan, Self::Irregular];

    pub fn key(self) -> &'static str {
        match self {
            Self::Godan => "godan",
            Self::Ichidan => "ichidan",
            Self::Irregular => "irregular",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.key() == key)
    }
}
