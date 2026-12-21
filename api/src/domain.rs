//! Types partagés par le scoring et les optimiseurs (aucune dépendance HTTP/BDD).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(clippy::upper_case_acronyms)] // codes affichés tels quels (L1, PL, LIGA…)
pub enum League {
    L1,
    PL,
    LIGA,
    L2,
    SA,
    LDC,
    LS,
}

impl League {
    pub const ALL: [League; 7] = [
        League::L1,
        League::PL,
        League::LIGA,
        League::L2,
        League::SA,
        League::LDC,
        League::LS,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        let up = s.to_uppercase();
        Self::ALL.into_iter().find(|l| l.code() == up)
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::L1 => "L1",
            Self::PL => "PL",
            Self::LIGA => "LIGA",
            Self::L2 => "L2",
            Self::SA => "SA",
            Self::LDC => "LDC",
            Self::LS => "LS",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::L1 => "Ligue 1",
            Self::PL => "Premier League",
            Self::LIGA => "Liga",
            Self::L2 => "Ligue 2",
            Self::SA => "Serie A",
            Self::LDC => "Ligue des Champions",
            Self::LS => "Ligue Super",
        }
    }
    /// Nom du fichier MPG Stats (backend.mpgstats.fr/leagues/{slug}.json).
    pub fn mpgstats_slug(self) -> &'static str {
        match self {
            Self::L1 => "Ligue-1",
            Self::PL => "Premier-League",
            Self::LIGA => "Liga",
            Self::L2 => "Ligue-2",
            Self::SA => "Serie-A",
            Self::LDC => "Ligue-des-Champions",
            Self::LS => "Ligue-Super",
        }
    }
    /// (langue, pays) pour les recherches Google Actualités.
    pub fn locale(self) -> (&'static str, &'static str) {
        match self {
            Self::PL => ("en", "GB"),
            Self::LIGA => ("es", "ES"),
            Self::SA => ("it", "IT"),
            _ => ("fr", "FR"),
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
    /// logo du club (MPG Stats)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_logo: Option<String>,
    /// maillot du club (MPG)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club_jersey: Option<String>,
    pub position: Position,
    pub cote: f64,
    pub avg_note: f64,
    pub nb_notes: u32,
    #[serde(default)]
    pub prev_avg_note: Option<f64>,
    /// matchs notés la saison passée (0 = inconnu)
    #[serde(default)]
    pub prev_nb_notes: u32,
    /// 0..1
    pub titu_rate: f64,
    /// matchs joués (titulaire ou entré) / matchs du club, 0..1. Une minute suffit
    /// pour être noté (REGLES §3), c'est donc lui qui dit « a joué ».
    #[serde(default)]
    pub play_rate: f64,
    pub goals: u32,
    #[serde(default)]
    pub last_notes: Vec<String>,
    #[serde(default)]
    pub injury: Option<String>,
    #[serde(default)]
    pub news_flag: Option<NewsFlag>,
    /// prix moyen payé aux enchères MPG (toutes ligues confondues, budget 500)
    #[serde(default)]
    pub auction_avg: Option<f64>,
    /// id du joueur chez MPG (`mpg_championship_player_{id}`), pour la synchro des équipes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mpg_id: Option<i64>,
    /// prix payés aux enchères MPG sur 6 semaines (MPG Stats, champ `a`) :
    /// toutes tailles de ligue, puis ligues de 6, 8 et 10 managers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auction: Option<[Option<PriceLaw>; 4]>,
}

/// Prix payés pour un joueur dans des ligues MPG d'une taille donnée (MPG Stats).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PriceLaw {
    /// nombre d'achats
    pub n: u32,
    /// prix aux probabilités `PriceLaw::P` : minimum, 10e centile, Q1, médiane, Q3, 90e centile, maximum
    pub q: [f64; 7],
    /// part des ligues où le joueur est acheté au tour 1, 0..1
    pub br1: f64,
}

impl PriceLaw {
    pub const P: [f64; 7] = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0];

    /// Part des prix payés au plus égaux à `x` (interpolation linéaire entre quantiles).
    pub fn cdf(&self, x: f64) -> f64 {
        if x < self.q[0] {
            return 0.0;
        }
        for i in 1..7 {
            if x < self.q[i] {
                let t = (x - self.q[i - 1]) / (self.q[i] - self.q[i - 1]);
                return Self::P[i - 1] + t * (Self::P[i] - Self::P[i - 1]);
            }
        }
        1.0
    }

    /// Prix au quantile `u` (0..1).
    pub fn quantile(&self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        for i in 1..7 {
            if u <= Self::P[i] {
                let t = (u - Self::P[i - 1]) / (Self::P[i] - Self::P[i - 1]);
                return self.q[i - 1] + t * (self.q[i] - self.q[i - 1]);
            }
        }
        self.q[6]
    }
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
    /// indice de sélection du prochain match : note attendue + `goal_edge`
    pub next_index: f64,
    /// part de `next_index` qui vient du taux de buts (pas de la note)
    #[serde(default)]
    pub goal_edge: f64,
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
