//! Moteur de match MPG en remplacements tactiques (REGLES §2, §4.1, §5, §6), sans atouts.
//! Sert au backtest « simulation » de `tests.rs` : rejouer des journées passées avec les vraies notes.
use crate::domain::Line;

/// Ce qu'un joueur a fait sur la journée, s'il a joué.
#[derive(Debug, Clone, Copy)]
pub struct Played {
    pub note: f64,
    pub goals: u32,
    pub csc: u32,
}

/// Une compo envoyée avant le coup d'envoi.
pub struct Compo {
    /// (ligne du poste, id) : 1 G puis les joueurs de champ
    pub xi: Vec<(Line, String)>,
    /// remplaçants dans l'ordre du banc, avec leur ligne
    pub bench: Vec<(Line, String)>,
    pub captain: Option<String>,
    /// (entrant, sortant, seuil) : l'entrant remplace le sortant si sa note est < seuil
    pub subs: Vec<(String, String, f64)>,
    /// bonus par défenseur titulaire (§2)
    pub def_bonus: f64,
}

/// Un poste de la compo finale.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub line: Line,
    pub note: f64,
    pub goals: u32,
    pub csc: u32,
    pub rotaldo: bool,
}

const ROTALDO: Slot = Slot { line: Line::G, note: 2.5, goals: 0, csc: 0, rotaldo: true };

/// Compo finale : changements tactiques, puis automatiques, puis Rotaldos (§4.1), avec les bonus.
pub fn resolve(c: &Compo, perf: &dyn Fn(&str) -> Option<Played>) -> Vec<Slot> {
    // (indice du banc ou None pour le titulaire, malus)
    let mut who: Vec<Option<(Option<usize>, f64)>> = c.xi.iter().map(|_| Some((None, 0.0))).collect();
    let mut used = vec![false; c.bench.len()];
    for (inn, out, below) in &c.subs {
        let (Some(k), Some(j)) = (
            c.xi.iter().position(|x| &x.1 == out),
            c.bench.iter().position(|b| &b.1 == inn),
        ) else { continue };
        if used[j] || c.xi[k].0 == Line::G || who[k] != Some((None, 0.0)) || perf(inn).is_none() {
            continue;
        }
        if perf(out).is_none_or(|p| p.note < *below) {
            who[k] = Some((Some(j), 0.0));
            used[j] = true;
        }
    }
    // titulaires absents : même poste d'abord, puis un poste plus défensif à −1 par ligne sautée
    for cross in [false, true] {
        for (k, (line, id)) in c.xi.iter().enumerate() {
            if who[k] != Some((None, 0.0)) || perf(id).is_some() {
                continue;
            }
            let pick = c
                .bench
                .iter()
                .enumerate()
                .filter(|(j, b)| !used[*j] && perf(&b.1).is_some())
                .filter(|(_, b)| if cross { b.0 != Line::G && b.0 < *line } else { b.0 == *line })
                .min_by_key(|(j, b)| (*line as u8 - b.0 as u8, *j));
            who[k] = match pick {
                Some((j, b)) => {
                    used[j] = true;
                    Some((Some(j), (*line as u8 - b.0 as u8) as f64))
                }
                None if cross => None,
                None => who[k],
            };
        }
    }
    c.xi.iter()
        .zip(who)
        .map(|((line, id), w)| {
            let (id, starter, malus) = match w {
                Some((None, _)) => (id.as_str(), true, 0.0),
                Some((Some(j), m)) => (c.bench[j].1.as_str(), false, m),
                None => return Slot { line: *line, ..ROTALDO },
            };
            let Some(p) = perf(id) else { return Slot { line: *line, ..ROTALDO } };
            let mut note = p.note - malus;
            if starter && *line == Line::D {
                note += c.def_bonus;
            }
            if starter && c.captain.as_deref() == Some(id) {
                note += 0.5;
            }
            Slot { line: *line, note, goals: p.goals, csc: p.csc, rotaldo: false }
        })
        .collect()
}

/// Buts de `att` contre `def` (§5). `att_wins_ties` : vrai pour l'équipe à domicile en ligue
/// classique, toujours vrai en Tournoi et Ligue Express.
pub fn goals(att: &[Slot], def: &[Slot], att_wins_ties: bool) -> u32 {
    let mut real: u32 = att.iter().map(|s| s.goals).sum();
    let gk = def.iter().find(|s| s.line == Line::G).map_or(2.5, |s| s.note);
    // arrêt MPG : un but réel annulé, ni CSC ni but MPG (§5.3)
    if gk >= 8.0 && real > 0 {
        real -= 1;
    }
    let rotaldos = def.iter().filter(|s| s.rotaldo).count() as u32;
    let csc: u32 = def.iter().map(|s| s.csc).sum::<u32>() + (rotaldos / 3).min(3);
    let avg = |l: Line| {
        let v: Vec<f64> = def.iter().filter(|s| s.line == l).map(|s| s.note).collect();
        if v.is_empty() { 2.5 } else { v.iter().sum::<f64>() / v.len() as f64 }
    };
    let beats = |n: f64, wall: f64| n > wall || (n == wall && att_wins_ties);
    let mpg = att
        .iter()
        .filter(|s| s.line != Line::G && !s.rotaldo && s.goals == 0 && s.note >= 5.0)
        .filter(|s| {
            let path: &[Line] = match s.line {
                Line::D => &[Line::A, Line::M, Line::D],
                Line::M => &[Line::M, Line::D],
                _ => &[Line::D],
            };
            let mut n = s.note;
            for (i, l) in path.iter().enumerate() {
                if !beats(n, avg(*l)) {
                    return false;
                }
                n -= if i == 0 { 1.0 } else { 0.5 };
            }
            beats(n, gk)
        })
        .count() as u32;
    real + csc + mpg
}
