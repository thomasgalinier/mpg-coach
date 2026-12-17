//! Types partagés par le scoring et les optimiseurs (aucune dépendance HTTP/BDD).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(clippy::upper_case_acronyms)] // codes affichés tels quels (L1, PL, LIGA)
pub enum League {
    L1,
    PL,
    LIGA,
}

impl League {
    pub const ALL: [League; 3] = [League::L1, League::PL, League::LIGA];

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "L1" => Some(Self::L1),
            "PL" => Some(Self::PL),
            "LIGA" => Some(Self::LIGA),
            _ => None,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::L1 => "L1",
            Self::PL => "PL",
            Self::LIGA => "LIGA",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::L1 => "Ligue 1",
            Self::PL => "Premier League",
            Self::LIGA => "Liga",
        }
    }
    /// Code football-data.org (plan gratuit).
    pub fn fd_code(self) -> &'static str {
        match self {
            Self::L1 => "FL1",
            Self::PL => "PL",
            Self::LIGA => "PD",
        }
    }
    /// (langue, pays) pour les recherches Google Actualités.
    pub fn locale(self) -> (&'static str, &'static str) {
        match self {
            Self::L1 => ("fr", "FR"),
            Self::PL => ("en", "GB"),
            Self::LIGA => ("es", "ES"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Position {
    G,
    DC,
    DL,
    MD,
    MO,
    A,
}

/// Ligne MPG : les contraintes d'effectif se font par ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Line {
    G,
    D,
    M,
    A,
}

impl Line {
    pub const ALL: [Line; 4] = [Line::G, Line::D, Line::M, Line::A];
}

impl Position {
    pub fn line(self) -> Line {
        match self {
            Self::G => Line::G,
            Self::DC | Self::DL => Line::D,
            Self::MD | Self::MO => Line::M,
            Self::A => Line::A,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_uppercase().as_str() {
            "G" | "GB" | "GK" => Self::G,
            "DC" | "D" => Self::DC,
            "DL" => Self::DL,
            "MD" | "M" | "MC" => Self::MD,
            "MO" => Self::MO,
            "A" | "ATT" | "FW" => Self::A,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NewsFlag {
    Injured,
    Doubtful,
    Suspended,
    Returning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStats {
    pub id: String,
    pub league: League,
    pub name: String,
    /// code club MPG (ex. PSG, OM)
    pub club: String,
    pub position: Position,
    pub cote: f64,
    pub avg_note: f64,
    pub nb_notes: u32,
    #[serde(default)]
    pub prev_avg_note: Option<f64>,
    /// 0..1
    pub titu_rate: f64,
    pub goals: u32,
    #[serde(default)]
    pub last_notes: Vec<String>,
    #[serde(default)]
    pub injury: Option<String>,
    #[serde(default)]
    pub news_flag: Option<NewsFlag>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixtureContext {
    /// probabilité de victoire du club au prochain match, 0..1
    pub win_prob: f64,
    pub home: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scored {
    #[serde(flatten)]
    pub p: PlayerStats,
    pub line: Line,
    /// probabilité estimée d'être titulaire au prochain match, 0..1
    pub play_prob: f64,
    /// note attendue au prochain match
    pub next_index: f64,
    /// valeur saison (mercato, tournoi), échelle arbitraire
    pub season_value: f64,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadRules {
    pub min: HashMap<Line, u32>,
    #[serde(default)]
    pub max: HashMap<Line, u32>,
    pub size_min: u32,
    pub size_max: u32,
}

impl Default for SquadRules {
    /// MPG : 2 G, 6 D, 6 M, 4 A au minimum.
    fn default() -> Self {
        Self {
            min: HashMap::from([(Line::G, 2), (Line::D, 6), (Line::M, 6), (Line::A, 4)]),
            max: HashMap::from([(Line::G, 3), (Line::D, 9), (Line::M, 9), (Line::A, 6)]),
            size_min: 18,
            size_max: 24,
        }
    }
}

impl SquadRules {
    pub fn min_of(&self, l: Line) -> u32 {
        *self.min.get(&l).unwrap_or(&0)
    }
    pub fn max_of(&self, l: Line) -> u32 {
        *self.max.get(&l).unwrap_or(&99)
    }
}

pub fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
