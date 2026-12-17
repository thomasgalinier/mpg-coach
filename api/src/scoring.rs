//! Scoring transparent et réglable : on classe des joueurs, on ne prédit pas une note au dixième.

use crate::domain::*;
use once_cell::sync::Lazy;
use regex::Regex;

#[derive(Debug, Clone, Copy)]
pub struct Weights {
    /// poids de la moyenne saison
    pub season: f64,
    /// poids de la forme (dernières notes)
    pub recent: f64,
    /// amplitude du bonus/malus de match, en points de note
    pub fixture: f64,
    /// valeur d'un but par match, en points de note (bonus MPG)
    pub goal_bonus: f64,
    /// poids de la saison passée quand il y a peu de matchs (équivaut à N matchs)
    pub prev_season_prior: f64,
}

pub const DEFAULT_WEIGHTS: Weights = Weights {
    season: 0.6,
    recent: 0.4,
    fixture: 0.8,
    goal_bonus: 1.0,
    prev_season_prior: 4.0,
};

/// "(6.5*)" -> 6.5
pub fn parse_note(raw: &str) -> Option<f64> {
    static NUM: Lazy<Regex> = Lazy::new(|| Regex::new(r"\d+(\.\d+)?").unwrap());
    NUM.find(raw).and_then(|m| m.as_str().parse().ok())
}

pub fn recent_average(last: &[String]) -> Option<f64> {
    let v: Vec<f64> = last.iter().filter_map(|n| parse_note(n)).collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// Moyenne lissée : avec peu de matchs, on tire vers la saison passée (ou 5).
pub fn shrunk_average(p: &PlayerStats, w: &Weights) -> f64 {
    let prior = p.prev_avg_note.unwrap_or(5.0);
    let n = p.nb_notes as f64;
    (p.avg_note * n + prior * w.prev_season_prior) / (n + w.prev_season_prior)
}

/// (disponible, facteur de temps de jeu)
pub fn availability(p: &PlayerStats) -> (bool, f64) {
    static OUT: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(ligament|crois|sem\.|suspendu|sursis|hors groupe|fracture|op[ée]r)")
            .unwrap()
    });
    static DOUBT: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)(incertain|reprise|g[êe]ne|douleur)").unwrap());
    match p.news_flag {
        Some(NewsFlag::Injured | NewsFlag::Suspended) => return (false, 0.0),
        Some(NewsFlag::Doubtful) => return (true, 0.5),
        _ => {}
    }
    let inj = p.injury.as_deref().unwrap_or("");
    if DOUBT.is_match(inj) {
        (true, 0.5)
    } else if OUT.is_match(inj) {
        (false, 0.0)
    } else {
        (true, 1.0)
    }
}

pub fn score(p: PlayerStats, fx: Option<FixtureContext>, w: &Weights) -> Scored {
    let base = shrunk_average(&p, w);
    let rec = recent_average(&p.last_notes).unwrap_or(base);
    let (available, factor) = availability(&p);
    let fixture_bonus = fx.map_or(0.0, |f| (f.win_prob - 0.35) * w.fixture);
    let goal_rate = if p.nb_notes > 0 {
        p.goals as f64 / p.nb_notes as f64
    } else {
        0.0
    };
    let next_index = round2(w.season * base + w.recent * rec + fixture_bonus);
    let play_prob = round2(p.titu_rate * factor);
    // Ce que le joueur rapporte par journée au-dessus d'un remplaçant (~4.5), pondéré par son temps de jeu.
    let season_value = round2(
        (base - 4.5 + goal_rate * w.goal_bonus).max(0.0)
            * p.titu_rate
            * if available { 1.0 } else { 0.6 },
    );
    let line = p.position.line();
    Scored {
        p,
        line,
        play_prob,
        next_index,
        season_value,
        available,
    }
}

/// Score de sélection pour une compo : on pénalise fort le risque de ne pas jouer.
pub fn lineup_score(s: &Scored) -> f64 {
    if !s.available {
        return -10.0;
    }
    s.next_index - (1.0 - s.play_prob) * 2.2
}

#[derive(Debug, Clone, Copy)]
pub struct TeamForm {
    /// points par match
    pub ppg: f64,
    /// différence de buts par match
    pub gdpg: f64,
}

/// Modèle logistique simple + avantage du terrain → (dom, nul, ext).
pub fn win_probabilities(home: TeamForm, away: TeamForm, home_adv: f64) -> (f64, f64, f64) {
    let diff = (home.ppg - away.ppg) * 1.1 + (home.gdpg - away.gdpg) * 0.6 + home_adv;
    let draw = (0.3 - diff.abs() * 0.06).max(0.18);
    let p_home = (1.0 - draw) / (1.0 + (-diff * 1.4).exp());
    (round2(p_home), round2(draw), round2(1.0 - draw - p_home))
}
