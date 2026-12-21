//! Moteur de match MPG en remplacements tactiques (REGLES §2, §4.1, §5, §6), avec les atouts
//! qui ne dépendent pas de l'adversaire (§7 : Zahia, McDo+, Suarez, Cheat code).
//! Sert à choisir la compo (matchs tirés au hasard, `expected_points`) et au backtest
//! « simulation » de `tests.rs`, qui rejoue des journées passées avec les vraies notes.
use crate::domain::{Line, Scored};

/// Ce qu'un joueur a fait sur la journée, s'il a joué.
#[derive(Debug, Clone, Copy)]
pub struct Played {
    pub note: f64,
    pub goals: u32,
    pub csc: u32,
}

/// Une compo envoyée avant le coup d'envoi.
#[derive(Clone)]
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
    pub atout: Option<Atout>,
}

/// Atouts simulés (REGLES §7). Valise, Miroir, Tonton Pat' et 4-2-4 dépendent de l'adversaire : pas encore simulés.
#[derive(Debug, Clone, PartialEq)]
pub enum Atout {
    /// +0,5 à chaque titulaire au coup d'envoi, gardien compris
    Zahia,
    /// +1 au titulaire visé (hors gardien, pas le capitaine), perdu s'il est remplacé
    McDo(String),
    /// −1 au gardien adverse, remplaçant compris
    Suarez,
    /// −0,5 aux joueurs de champ adverses de la compo finale
    Cheat,
}

/// Effet de notre atout sur la compo finale adverse (§7, étape 3 de l'ordre de calcul).
pub fn strike(opp: &mut [Slot], a: Option<&Atout>) {
    for s in opp.iter_mut().filter(|s| !s.rotaldo) {
        match (a, s.line) {
            (Some(Atout::Suarez), Line::G) => s.note -= 1.0,
            (Some(Atout::Cheat), l) if l != Line::G => s.note -= 0.5,
            _ => {}
        }
    }
}

/// Un poste de la compo finale.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub line: Line,
    pub note: f64,
    pub goals: u32,
    pub csc: u32,
    pub rotaldo: bool,
    /// bonus défense compris dans `note` (le départage du Tournoi l'enlève, §10)
    pub def_bonus: f64,
}

const ROTALDO: Slot = Slot { line: Line::G, note: 2.5, goals: 0, csc: 0, rotaldo: true, def_bonus: 0.0 };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 3 / 1 / 0, égalités de duel à l'équipe à domicile (§5.2)
    Ligue,
    /// élimination directe : égalités de duel à l'attaque, nul départagé à la moyenne (§10)
    Tournoi,
}

/// Ce que rapporte le match à `a` : 3 / 1 / 0 en ligue, 1 si qualifié en tournoi (0,5 au tirage au sort).
pub fn result(a: &[Slot], b: &[Slot], a_home: bool, mode: Mode) -> f64 {
    let ties = |home: bool| mode == Mode::Tournoi || home;
    let (ga, gb) = (goals(a, b, ties(a_home)), goals(b, a, ties(!a_home)));
    match (ga.cmp(&gb), mode) {
        (std::cmp::Ordering::Greater, Mode::Ligue) => 3.0,
        (std::cmp::Ordering::Greater, Mode::Tournoi) => 1.0,
        (std::cmp::Ordering::Less, _) => 0.0,
        (std::cmp::Ordering::Equal, Mode::Ligue) => 1.0,
        (std::cmp::Ordering::Equal, Mode::Tournoi) => tiebreak(a, b),
    }
}

/// Départage du Tournoi (§10) : moyenne des 11 sans bonus défense (capitaine compris),
/// puis moyenne de l'attaque, du milieu, de la défense, du gardien, puis tirage au sort.
fn tiebreak(a: &[Slot], b: &[Slot]) -> f64 {
    let avg = |t: &[Slot], l: Option<Line>| {
        let v: Vec<f64> = t.iter().filter(|s| l.is_none_or(|l| s.line == l)).map(|s| s.note - s.def_bonus).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    for l in [None, Some(Line::A), Some(Line::M), Some(Line::D), Some(Line::G)] {
        let (x, y) = (avg(a, l), avg(b, l));
        if (x - y).abs() > 1e-9 {
            return if x > y { 1.0 } else { 0.0 };
        }
    }
    0.5
}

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
            let def_bonus = if starter && *line == Line::D { c.def_bonus } else { 0.0 };
            note += def_bonus;
            if starter && c.captain.as_deref() == Some(id) {
                note += 0.5;
            }
            match &c.atout {
                Some(Atout::Zahia) if starter => note += 0.5,
                Some(Atout::McDo(t)) if starter && t == id => note += 1.0,
                _ => {}
            }
            Slot { line: *line, note, goals: p.goals, csc: p.csc, rotaldo: false, def_bonus }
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

/// Générateur pseudo-aléatoire (xorshift) : reproductible, sans dépendance.
pub struct Rng(pub u64);

impl Rng {
    pub fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// loi normale centrée réduite (Box-Muller)
    fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.f()).ln()).sqrt() * (std::f64::consts::TAU * self.f()).cos()
    }
}

/// Mesuré sur les 4 grands championnats, saison 2026/27, par ligne G, D, M, A :
/// écart type des notes d'un même joueur d'un match à l'autre…
const NOTE_SD: [f64; 4] = [1.15, 0.83, 0.79, 0.87];
/// … buts par match joué…
const GOAL_RATE: [f64; 4] = [0.0, 0.037, 0.09, 0.21];
/// … et note moyenne d'un titulaire adverse type (un peu au-dessus de la moyenne des joueurs notés).
const OPP_NOTE: [f64; 4] = [5.6, 5.3, 5.5, 5.4];

fn half(x: f64) -> f64 {
    ((x * 2.0).round() / 2.0).clamp(0.5, 10.0)
}

/// Une journée tirée au hasard : le joueur joue selon `play_prob`, marque selon son taux de buts
/// (lissé vers celui de sa ligne), et sa note est tirée autour de son indice.
pub fn draw(r: &mut Rng, s: &Scored) -> Option<Played> {
    if !s.available || r.f() >= s.play_prob {
        return None;
    }
    let l = s.line as usize;
    let rate = ((s.p.goals as f64 + 2.0 * GOAL_RATE[l]) / (s.p.nb_notes as f64 + 2.0)).min(0.8);
    let goal = r.f() < rate;
    // un but fait monter la note : l'indice moyen est réparti entre matchs avec et sans but
    let mu = s.next_index - s.goal_edge - rate + if goal { 1.0 } else { 0.0 };
    Some(Played { note: half(mu + NOTE_SD[l] * r.normal()), goals: goal as u32, csc: 0 })
}

/// Adversaire type : 4-4-2 complet, bonus défense compris.
pub(crate) fn opponent(r: &mut Rng) -> Vec<Slot> {
    [(Line::G, 1), (Line::D, 4), (Line::M, 4), (Line::A, 2)]
        .into_iter()
        .flat_map(|(line, n)| std::iter::repeat_n(line, n))
        .map(|line| {
            let l = line as usize;
            let goal = r.f() < GOAL_RATE[l];
            let bonus = if line == Line::D { 0.5 } else { 0.0 };
            let note = half(OPP_NOTE[l] + if goal { 1.0 } else { 0.0 } + NOTE_SD[l] * r.normal()) + bonus;
            Slot { line, note, goals: goal as u32, csc: 0, rotaldo: false, def_bonus: bonus }
        })
        .collect()
}

/// Adversaire réel : son onze de départ, tiré comme le nôtre (`draw`) ; un titulaire qui ne joue pas
/// est remplacé par une note moyenne de sa ligne. Bonus défense selon son nombre de défenseurs.
pub(crate) fn opponent_from(r: &mut Rng, xi: &[Scored]) -> Vec<Slot> {
    let bonus = crate::optimizer::defense_bonus(xi.iter().filter(|s| s.line == Line::D).count() as u32);
    xi.iter()
        .map(|s| {
            let l = s.line as usize;
            let (note, goals) = match draw(r, s) {
                Some(p) => (p.note, p.goals),
                None => (OPP_NOTE[l], 0),
            };
            let b = if s.line == Line::D { bonus } else { 0.0 };
            Slot { line: s.line, note: note + b, goals, csc: 0, rotaldo: false, def_bonus: b }
        })
        .collect()
}

/// Ce que rapporte en moyenne une compo contre l'adversaire type (`result` : points en ligue,
/// probabilité de qualification en tournoi), sur `n` matchs tirés, moitié à domicile.
/// Même graine = mêmes tirages : les compos d'un même effectif se comparent à armes égales.
pub fn expected_points(c: &Compo, squad: &[Scored], n: usize, seed: u64, mode: Mode) -> f64 {
    expected_points_vs(c, squad, n, seed, mode, &[])
}

/// Comme `expected_points`, contre le onze adverse `opp` s'il est connu (vide : adversaire type).
pub fn expected_points_vs(c: &Compo, squad: &[Scored], n: usize, seed: u64, mode: Mode, opp: &[Scored]) -> f64 {
    let mut squad: Vec<&Scored> = squad.iter().collect();
    squad.sort_by(|a, b| a.p.id.cmp(&b.p.id));
    let index: std::collections::HashMap<&str, usize> = squad.iter().enumerate().map(|(i, s)| (s.p.id.as_str(), i)).collect();
    let mut r = Rng(seed | 1);
    let mut pts = 0.0;
    for i in 0..n {
        let day: Vec<Option<Played>> = squad.iter().map(|s| draw(&mut r, s)).collect();
        let me = resolve(c, &|id: &str| index.get(id).and_then(|&k| day[k]));
        let mut adv = if opp.len() == 11 { opponent_from(&mut r, opp) } else { opponent(&mut r) };
        strike(&mut adv, c.atout.as_ref());
        pts += result(&me, &adv, i % 2 == 0, mode);
    }
    pts / n as f64
}
