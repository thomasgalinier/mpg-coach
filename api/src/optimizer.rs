//! Optimiseurs : tournoi (sac à dos multi-contraintes en PLNE), enchères, compo.

use crate::domain::*;
use crate::scoring::lineup_score;
use good_lp::{Expression, Solution, SolverModel, Variable, microlp, variable, variables};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------- tournoi

pub struct SquadInput<'a> {
    pub pool: &'a [Scored],
    pub budget: f64,
    pub rules: &'a SquadRules,
    /// coût de chaque joueur (cote en tournoi, prix estimé en enchères)
    pub price: &'a dyn Fn(&Scored) -> f64,
    pub locked: &'a [String],
    pub excluded: &'a [String],
    /// max de joueurs d'un même club (0 = libre)
    pub max_per_club: u32,
    /// part de sa valeur que garde un remplaçant : [2e gardien, joueur de champ] ([1, 1] : tous comptent pareil)
    pub bench_weight: [f64; 2],
    /// valeur ajoutée par M€ de prix (0,0005 : simple départage des égalités)
    pub cost_bonus: f64,
}

/// Titulaires comptés par le sac à dos : 1 G, 3 à 5 D, 3 à 5 M, 1 à 3 A, 10 joueurs de champ (REGLES §2).
const STARTERS: [(Line, f64, f64); 4] = [(Line::G, 1.0, 1.0), (Line::D, 3.0, 5.0), (Line::M, 3.0, 5.0), (Line::A, 1.0, 3.0)];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    #[serde(flatten)]
    pub s: Scored,
    pub cost: f64,
    /// compté comme titulaire par le sac à dos (sinon remplaçant, à `bench_weight` de sa valeur)
    pub starter: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadResult {
    pub feasible: bool,
    pub players: Vec<Picked>,
    pub total_cost: f64,
    pub total_value: f64,
    pub leftover: f64,
    pub by_line: HashMap<Line, u32>,
}

/// Maximise la valeur sous budget, avec min/max par ligne et taille d'effectif.
/// Un infime bonus par M€ départage les égalités au profit des joueurs plus sûrs.
/// Effectif de tournoi : joueurs de champ qui jouent au moins 70 % des matchs de leur club, et le 2e gardien
/// est la doublure du titulaire (même club, la plus grosse cote) : il joue quand le titulaire ne joue pas.
/// Saisons 2024 et 2025 de l'API MPG : +6,3 et +4,1 % de qualification ; banc à 30 % de sa valeur : −2,5 %
/// (SIMULATIONS §2.12).
pub fn tournament_squad(inp: SquadInput) -> SquadResult {
    tournament_squad_with(inp, 0.7)
}

pub fn tournament_squad_with(inp: SquadInput, min_play: f64) -> SquadResult {
    let mut excluded = inp.excluded.to_vec();
    excluded.extend(
        inp.pool
            .iter()
            .filter(|s| s.line != Line::G && s.p.play_rate < min_play && !inp.locked.contains(&s.p.id))
            .map(|s| s.p.id.clone()),
    );
    let strict = SquadInput { excluded: &excluded, ..inp };
    // pas assez de joueurs réguliers dans le budget : sans la règle
    let inp = if optimize_squad(SquadInput { ..strict }).feasible { strict } else { inp };
    let first = optimize_squad(SquadInput { ..inp });
    let Some(g1) = first.players.iter().find(|p| p.starter && p.s.line == Line::G) else { return first };
    let backup = inp
        .pool
        .iter()
        .filter(|s| s.line == Line::G && s.p.club == g1.s.p.club && s.p.id != g1.s.p.id && !inp.excluded.contains(&s.p.id))
        .max_by(|a, b| a.p.cote.total_cmp(&b.p.cote));
    let Some(backup) = backup else { return first };
    let mut locked = inp.locked.to_vec();
    locked.extend([g1.s.p.id.clone(), backup.p.id.clone()]);
    let second = optimize_squad(SquadInput { locked: &locked, ..inp });
    if second.feasible { second } else { first }
}

pub fn optimize_squad(inp: SquadInput) -> SquadResult {
    let excluded: HashSet<&String> = inp.excluded.iter().collect();
    let locked: HashSet<&String> = inp.locked.iter().collect();
    let cands: Vec<&Scored> = inp
        .pool
        .iter()
        .filter(|s| !excluded.contains(&s.p.id) && (s.available || locked.contains(&s.p.id)))
        .collect();

    let mut vars = variables!();
    let xs: Vec<Variable> = cands
        .iter()
        .map(|_| vars.add(variable().binary()))
        .collect();
    let costs: Vec<f64> = cands.iter().map(|s| (inp.price)(s)).collect();

    // y : part titulaire du joueur (continue : à x entier, l'optimum la met à 0 ou 1, les meilleurs de chaque ligne)
    let depth = inp.bench_weight != [1.0, 1.0];
    let ys: Vec<Variable> = if depth { cands.iter().map(|_| vars.add(variable().min(0.0).max(1.0))).collect() } else { vec![] };
    let w = |s: &Scored| inp.bench_weight[(s.line != Line::G) as usize];
    let objective: Expression = xs
        .iter()
        .zip(&cands)
        .zip(&costs)
        .map(|((x, s), c)| (s.season_value * if depth { w(s) } else { 1.0 } + c * inp.cost_bonus) * *x)
        .sum::<Expression>()
        + ys.iter().zip(&cands).map(|(y, s)| s.season_value * (1.0 - w(s)) * *y).sum::<Expression>();
    let mut model = vars.maximise(objective).using(microlp);
    if depth {
        for (x, y) in xs.iter().zip(&ys) {
            model.add_constraint((Expression::from(*y) - *x).leq(0.0));
        }
        for (l, lo, hi) in STARTERS {
            let e: Expression = ys.iter().zip(&cands).filter(|(_, s)| s.line == l).map(|(y, _)| Expression::from(*y)).sum();
            model.add_constraint(e.clone().geq(lo));
            model.add_constraint(e.leq(hi));
        }
        let field: Expression = ys.iter().zip(&cands).filter(|(_, s)| s.line != Line::G).map(|(y, _)| Expression::from(*y)).sum();
        model.add_constraint(field.eq(10.0));
    }

    let budget: Expression = xs.iter().zip(&costs).map(|(x, c)| *c * *x).sum();
    model.add_constraint(budget.leq(inp.budget));
    let size: Expression = xs.iter().map(|x| Expression::from(*x)).sum();
    model.add_constraint(size.clone().geq(inp.rules.size_min as f64));
    model.add_constraint(size.leq(inp.rules.size_max as f64));
    for l in Line::ALL {
        let e: Expression = xs
            .iter()
            .zip(&cands)
            .filter(|(_, s)| s.line == l)
            .map(|(x, _)| Expression::from(*x))
            .sum();
        model.add_constraint(e.clone().geq(inp.rules.min_of(l) as f64));
        model.add_constraint(e.leq(inp.rules.max_of(l) as f64));
    }
    for (x, s) in xs.iter().zip(&cands) {
        if locked.contains(&s.p.id) {
            model.add_constraint(Expression::from(*x).eq(1.0));
        }
    }
    if inp.max_per_club > 0 {
        let mut by_club: HashMap<&str, Expression> = HashMap::new();
        for (x, s) in xs.iter().zip(&cands) {
            *by_club.entry(s.p.club.as_str()).or_default() += *x;
        }
        for (_, e) in by_club {
            model.add_constraint(e.leq(inp.max_per_club as f64));
        }
    }

    let mut out = SquadResult {
        feasible: false,
        players: vec![],
        total_cost: 0.0,
        total_value: 0.0,
        leftover: inp.budget,
        by_line: Line::ALL.iter().map(|l| (*l, 0)).collect(),
    };
    let Ok(sol) = model.solve() else { return out };
    out.feasible = true;
    for (i, ((x, s), c)) in xs.iter().zip(&cands).zip(&costs).enumerate() {
        if sol.value(*x) > 0.5 {
            out.players.push(Picked {
                s: (*s).clone(),
                cost: *c,
                starter: !depth || sol.value(ys[i]) > 0.5,
            });
        }
    }
    out.players
        .sort_by(|a, b| a.s.line.cmp(&b.s.line).then(b.cost.total_cmp(&a.cost)));
    out.total_cost = out.players.iter().map(|p| p.cost).sum();
    out.total_value = round2(out.players.iter().map(|p| p.s.season_value).sum());
    out.leftover = inp.budget - out.total_cost;
    for p in &out.players {
        *out.by_line.entry(p.s.line).or_default() += 1;
    }
    out
}

// ---------------------------------------------------------------- enchères

/// Draft à l'aveugle : chaque manager remet « joueur → mise », la plus haute
/// mise gagne, et on enchaîne les tours jusqu'à ce que tout le monde soit complet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Prudent,
    Equilibre,
    Agressif,
}

impl Style {
    /// Marge sur le prix de marché estimé, selon le nombre de managers de la ligue. Simulation du 21/12/2026
    /// (SIMULATIONS.md §2.7), marché calé sur les vrais mercatos : chaque autre manager vise ~15 joueurs, une mise
    /// sur deux à la cote. Meilleure marge : ≤ 0,9 à 2 managers, 1,0 à 6, 1,05 à 10, entre +0,1 et +0,27 pt
    /// par match face à l'ancienne marge fixe de 1,2. Prudent et agressif : 0,1 de moins ou de plus.
    /// Chance de gagner chaque enchère visée, quand MPG Stats connaît les prix du joueur. Simulation du
    /// 21/12/2026 sur un marché tiré des prix MPG Stats (SIMULATIONS.md §2.8) : 0,5 à 0,6 font le mieux
    /// (+0,04 pt par match face à la marge, à 4, 6, 8 et 10 managers) ; à 0,8 et plus, on surpaie (−0,1 à −0,2).
    fn target(self) -> f64 {
        match self {
            Self::Prudent => 0.5,
            Self::Equilibre => 0.6,
            Self::Agressif => 0.7,
        }
    }

    /// Repli quand MPG Stats n'a pas de prix pour le joueur.
    fn margin(self, managers: u32) -> f64 {
        let base = 0.875 + 0.0175 * managers.clamp(2, 10) as f64;
        base + match self {
            Self::Prudent => -0.1,
            Self::Equilibre => 0.0,
            Self::Agressif => 0.1,
        }
    }
}

/// Prix moyen payé / cote observé sur MPG (champ `auctionAvg`, ~5 000 joueurs, 7 championnats, 12/2026) :
/// médiane par ligne, plus 10 % à partir de 30 de cote et 30 % à partir de 40.
fn market_ratio(s: &Scored) -> f64 {
    let by_line = match s.line {
        Line::G => 1.07,
        Line::D => 1.10,
        Line::M => 1.12,
        Line::A => 1.28,
    };
    by_line * if s.p.cote >= 40.0 { 1.3 } else if s.p.cote >= 30.0 { 1.1 } else { 1.0 }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PastSale {
    pub cote: f64,
    pub price: f64,
}

pub struct Market<'a> {
    pub managers: u32,
    pub budget: f64,
    pub rules: &'a SquadRules,
    pub style: Style,
    pub history: &'a [PastSale],
    /// les autres managers de la draft, connus par leurs achats (vide au 1er tour)
    pub rivals: &'a [Rival],
    /// sac à dos du plan : part de valeur d'un remplaçant [2e gardien, champ], valeur par M€ de prix
    pub knapsack: ([f64; 2], f64),
}

/// Un autre manager de la draft : ce qu'il lui reste, ce qu'il doit encore acheter par ligne.
#[derive(Debug, Clone)]
pub struct Rival {
    pub left: f64,
    pub need: HashMap<Line, u32>,
    /// n'a jamais payé plus que la cote (mercato laissé en automatique) : ne fait pas monter les prix
    pub passive: bool,
}

/// Les autres managers d'après leurs achats `(joueur, prix, manager)`, comme la synchro MPG les donne.
pub fn rivals_from(pool: &[Scored], taken: &[(String, Option<f64>, String)], budget: f64, rules: &SquadRules) -> Vec<Rival> {
    let by_id: HashMap<&str, &Scored> = pool.iter().map(|s| (s.p.id.as_str(), s)).collect();
    let mut buys: HashMap<&str, Vec<(&Scored, f64)>> = HashMap::new();
    for (id, price, who) in taken {
        if let (Some(s), Some(p)) = (by_id.get(id.as_str()), price) {
            buys.entry(who.as_str()).or_default().push((s, *p));
        }
    }
    buys.into_values()
        .map(|b| Rival {
            left: budget - b.iter().map(|(_, p)| p).sum::<f64>(),
            need: Line::ALL
                .iter()
                .map(|l| (*l, rules.min_of(*l).saturating_sub(b.iter().filter(|(s, _)| s.line == *l).count() as u32)))
                .collect(),
            passive: b.len() >= 5 && b.iter().all(|(s, p)| *p <= s.p.cote),
        })
        .collect()
}

/// Prix poussé par les autres managers à partir du 2e tour (mercato LIGA du 21/12/2026) : un manager actif
/// mise à peu près son argent restant par place à remplir, plus pour une grosse cote (référence 20).
/// Sur les 15 ventes disputées du tour 2 : estimation médiane = prix payé, au lieu de 1,64 × moins.
fn rival_pressure(s: &Scored, rivals: &[Rival]) -> f64 {
    let per_slot = rivals
        .iter()
        .filter(|r| !r.passive && r.need.get(&s.line).is_some_and(|n| *n > 0))
        .map(|r| r.left / r.need.values().sum::<u32>() as f64)
        .fold(0.0, f64::max);
    per_slot * (s.p.cote / 20.0).clamp(0.6, 1.5)
}

/// Plus que ce qu'un autre manager peut payer ne sert à rien : son reste moins ses autres places au prix plancher.
/// None tant qu'un manager n'a rien acheté (son budget est inconnu de nous, donc entier).
fn rival_ceiling(s: &Scored, m: &Market, floor: f64) -> Option<f64> {
    if m.rivals.is_empty() || (m.rivals.len() as u32) + 1 < m.managers {
        return None;
    }
    m.rivals
        .iter()
        .map(|r| {
            let slots = r.need.values().sum::<u32>();
            let others = if r.need.get(&s.line).is_some_and(|n| *n > 0) { slots - 1 } else { slots };
            r.left - others as f64 * floor
        })
        .reduce(f64::max)
        .map(|c| c + 1.0)
}

const TIERS: [(f64, f64); 4] = [(0.0, 9.0), (10.0, 19.0), (20.0, 29.0), (30.0, 999.0)];

/// (nombre de ventes, ratio médian prix/cote) par tranche de cote
fn learned_ratios(history: &[PastSale]) -> Vec<(usize, Option<f64>)> {
    TIERS
        .iter()
        .map(|(lo, hi)| {
            let mut r: Vec<f64> = history
                .iter()
                .filter(|h| h.cote >= *lo && h.cote <= *hi && h.cote > 0.0)
                .map(|h| h.price / h.cote)
                .collect();
            r.sort_by(f64::total_cmp);
            (r.len(), r.get(r.len() / 2).copied())
        })
        .collect()
}

/// Loi des prix payés pour ce joueur dans les ligues MPG de la taille de la nôtre (MPG Stats, 6 semaines),
/// en M€ sur un budget de 500, jamais sous la cote actuelle. Ligues de 6, 8 ou 10, sinon toutes tailles ;
/// à 2 ou 4 managers, on prolonge la baisse observée entre 8 et 6.
pub fn price_law(s: &Scored, managers: u32) -> Option<PriceLaw> {
    let a = s.p.auction.as_ref()?;
    let mut law = match managers {
        0..=6 => a[1],
        7..=8 => a[2],
        _ => a[3],
    }
    .or(a[0])?;
    if managers < 6
        && let (Some(l6), Some(l8)) = (a[1], a[2])
    {
        let steps = (6 - managers.max(2)) as f64 / 2.0;
        let r = (l6.q[3] / l8.q[3]).clamp(0.8, 1.0).powf(steps);
        law.q.iter_mut().for_each(|q| *q *= r);
        law.br1 *= (l6.br1 / l8.br1.max(1e-9)).clamp(0.5, 1.0).powf(steps);
    }
    law.q.iter_mut().for_each(|q| *q = q.max(s.p.cote));
    Some(law)
}

/// Chance qu'un autre manager achète ce joueur : son taux d'achat au tour 1 dans les ligues de cette taille ;
/// 0 quand on connaît tous les autres managers et qu'aucun ne cherche plus ce poste.
fn rival_chance(s: &Scored, law: &PriceLaw, m: &Market) -> f64 {
    let all_known = !m.rivals.is_empty() && m.rivals.len() as u32 + 1 >= m.managers;
    if all_known && !m.rivals.iter().any(|r| r.need.get(&s.line).is_some_and(|n| *n > 0)) {
        return 0.0;
    }
    law.br1
}

/// Chance de gagner avec cette mise (budget 500) : perdu seulement si un autre le veut et paie plus.
fn p_win(law: &PriceLaw, rival: f64, bid: f64) -> f64 {
    1.0 - rival * (1.0 - law.cdf(bid))
}

/// Plus petite mise (budget 500) qui gagne avec la chance `target` : la cote si les autres le veulent peu.
pub fn bid_for(law: &PriceLaw, rival: f64, target: f64, cote: f64) -> f64 {
    if rival <= 1.0 - target {
        return cote;
    }
    law.quantile(1.0 - (1.0 - target) / rival).ceil().max(cote)
}

/// Chance de gagner le joueur avec cette mise, si MPG Stats connaît ses prix.
pub fn win_prob(s: &Scored, m: &Market, bid: f64) -> Option<f64> {
    let law = price_law(s, m.managers)?;
    Some(p_win(&law, rival_chance(s, &law, m), bid * 500.0 / m.budget))
}

/// Mise à prévoir par joueur. Avec les prix MPG Stats : la mise qui gagne avec la chance visée par le style
/// (`Style::target`) ; sinon cote × ratio observé sur MPG par ligne × marge (`Style::margin`). Corrigée par les
/// prix déjà payés dans la draft et, à partir du 2e tour, par le budget des autres managers.
pub fn estimate_prices(pool: &[Scored], m: &Market) -> HashMap<String, f64> {
    let scale = m.budget / 500.0;
    let ratios = learned_ratios(m.history);
    let floor = pool.iter().map(|s| s.p.cote).filter(|c| *c > 0.0).fold(f64::INFINITY, f64::min).min(m.budget);
    let margin = m.style.margin(m.managers);
    let mut out = HashMap::new();
    for s in pool {
        // prix réellement payés dans cette draft, si on en a assez dans la tranche de cote
        let hist = TIERS
            .iter()
            .position(|(lo, hi)| s.p.cote >= *lo && s.p.cote <= *hi)
            .and_then(|t| match ratios[t] {
                (n, Some(med)) if n >= 3 => Some(((n as f64 / 20.0).min(0.7), med)),
                _ => None,
            });
        let base = match price_law(s, m.managers) {
            Some(law) => {
                let b = bid_for(&law, rival_chance(s, &law, m), m.style.target(), s.p.cote);
                hist.map_or(b, |(w, med)| b * (1.0 - w) + s.p.cote * med * margin * w) * scale
            }
            None => {
                let mut ratio = market_ratio(s);
                // prix moyen réellement payé sur ce joueur : il pèse plus que le ratio de sa ligne
                if let Some(avg) = s.p.auction_avg.filter(|_| s.p.cote > 0.0) {
                    ratio = 0.3 * ratio + 0.7 * avg / s.p.cote;
                }
                if let Some((w, med)) = hist {
                    ratio = ratio * (1.0 - w) + med * w;
                }
                s.p.cote * ratio * scale * margin
            }
        };
        let mut est = base.max(rival_pressure(s, m.rivals) * margin);
        if let Some(c) = rival_ceiling(s, m, floor) {
            est = est.min(c);
        }
        out.insert(s.p.id.clone(), est.round().max(s.p.cote));
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bid {
    pub player: Scored,
    pub bid: f64,
    pub market_price: f64,
    /// chance de gagner avec cette mise (prix MPG Stats), si on la connaît
    #[serde(skip_serializing_if = "Option::is_none")]
    pub win_prob: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BidPlan {
    pub feasible: bool,
    pub bids: Vec<Bid>,
    pub backups: HashMap<Line, Vec<Bid>>,
    pub needs: HashMap<Line, u32>,
    pub budget_left: f64,
    pub reserve: f64,
}

/// À acheter par ligne : le minimum légal, plus 1 D et 1 M de remplaçants si l'effectif maximum
/// de la ligue le permet (avec eux, +0,017 pt par match et un quart de Rotaldos en moins ;
/// au-delà de 20 joueurs, plus de gain, test `taille_effectif`).
fn squad_needs(rules: &SquadRules, owned: &[Scored]) -> HashMap<Line, u32> {
    let has = |l: Line| owned.iter().filter(|o| o.line == l).count() as u32;
    let mut needs: HashMap<Line, u32> = Line::ALL.iter().map(|l| (*l, rules.min_of(*l).saturating_sub(has(*l)))).collect();
    let mut room = rules.size_max.saturating_sub(owned.len() as u32 + needs.values().sum::<u32>());
    for l in [Line::D, Line::M] {
        let extra = (rules.min_of(l) + 1).min(rules.max_of(l)).saturating_sub(has(l) + needs[&l]).min(room);
        *needs.get_mut(&l).unwrap() += extra;
        room -= extra;
    }
    needs
}

/// Valeur gardée par un remplaçant dans le plan d'enchères : [2e gardien, joueur de champ], et valeur
/// ajoutée par M€ de prix estimé (le marché sait des choses que notre valeur saison ignore).
/// Test `mercato` (prix MPG Stats, cotes au coup d'envoi de la J5, 2 graines) : +0,17 / +0,19 pt par match
/// à 6 managers, +0,16 / +0,17 à 8, +0,12 / +0,12 à 10, et +0,13 à +0,21 sans bruit sur la valeur.
/// Remplaçants à 0,3 sans bonus de prix : −0,01 ; remplaçants à 0 : gros gain à 6 mais rien à 10.
/// Test `mercato_tours` (plusieurs tours, autres managers simulés) : remplaçants à 0,15 + bonus 0,01 font
/// −0,05 pt par match à 8 et 10 managers, égalité à 6. Les deux tests se contredisent : on garde la pleine valeur.
pub const PLAN_KNAPSACK: ([f64; 2], f64) = ([1.0, 1.0], 0.0005);

pub fn plan_bids(
    pool: &[Scored],
    m: &Market,
    budget_left: f64,
    owned: &[Scored],
    unavailable: &[String],
) -> BidPlan {
    let prices = estimate_prices(pool, m);
    let price = |s: &Scored| *prices.get(&s.p.id).unwrap_or(&s.p.cote);
    let needs = squad_needs(m.rules, owned);
    let to_buy: u32 = needs.values().sum();
    // les joueurs déjà achetés sont dans le sac à dos, gratuits et imposés : ils prennent leur place de titulaire
    let has = |l: Line| owned.iter().filter(|o| o.line == l).count() as u32;
    let total: HashMap<Line, u32> = needs.iter().map(|(l, n)| (*l, n + has(*l))).collect();
    let rules = SquadRules {
        min: total.clone(),
        max: total,
        size_min: to_buy + owned.len() as u32,
        size_max: to_buy + owned.len() as u32,
    };
    let owned_ids: HashSet<&str> = owned.iter().map(|o| o.p.id.as_str()).collect();
    let mut all: Vec<Scored> = pool.iter().filter(|s| !owned_ids.contains(s.p.id.as_str())).cloned().collect();
    all.extend(owned.iter().cloned());
    let locked: Vec<String> = owned.iter().map(|o| o.p.id.clone()).collect();
    let cost = |s: &Scored| if owned_ids.contains(s.p.id.as_str()) { 0.0 } else { price(s) };
    let excluded: Vec<String> = unavailable.to_vec();
    let solve = |cost: &dyn Fn(&Scored) -> f64| optimize_squad(SquadInput {
        pool: &all,
        budget: budget_left,
        rules: &rules,
        price: cost,
        locked: &locked,
        excluded: &excluded,
        max_per_club: 0,
        bench_weight: m.knapsack.0,
        cost_bonus: m.knapsack.1,
    });
    let mut res = solve(&cost);
    // fin de mercato : les prix estimés (poussés par des rivaux riches) dépassent ce qui reste ; on mise
    // quand même, au prix plancher (la cote), plutôt que de ne rien proposer
    if !res.feasible {
        res = solve(&|s: &Scored| if owned_ids.contains(s.p.id.as_str()) { 0.0 } else { s.p.cote });
    }
    res.players.retain(|p| !owned_ids.contains(p.s.p.id.as_str()));
    let counted = |p: &Picked| p.s.season_value * if p.starter { 1.0 } else { m.knapsack.0[(p.s.line != Line::G) as usize] };

    // Mise conseillée = prix estimé + une part du surplus, répartie selon la valeur comptée (un remplaçant
    // n'en reçoit presque pas) ; 20 % gardés en réserve.
    let surplus = (budget_left - res.total_cost).max(0.0);
    let spread = surplus - (surplus * 0.2).round();
    let total_val = res.players.iter().map(counted).sum::<f64>().max(1e-9);
    let mut bids: Vec<Bid> = res
        .players
        .iter()
        .map(|p| {
            let bid = p.cost + (spread * counted(p) / total_val).floor();
            Bid { player: p.s.clone(), bid, market_price: p.cost, win_prob: win_prob(&p.s, m, bid) }
        })
        .collect();
    bids.sort_by(|a, b| b.player.season_value.total_cmp(&a.player.season_value));

    // Plans B : meilleurs rapports valeur/prix non retenus, par ligne encore à compléter.
    let chosen: HashSet<&str> = res.players.iter().map(|p| p.s.p.id.as_str()).collect();
    let excl: HashSet<&str> = excluded.iter().map(String::as_str).chain(owned_ids.iter().copied()).collect();
    let mut backups = HashMap::new();
    for l in Line::ALL {
        if needs[&l] == 0 {
            continue;
        }
        let mut v: Vec<&Scored> = pool
            .iter()
            .filter(|s| {
                s.line == l
                    && s.available
                    && !chosen.contains(s.p.id.as_str())
                    && !excl.contains(s.p.id.as_str())
            })
            .collect();
        v.sort_by(|a, b| (b.season_value / price(b)).total_cmp(&(a.season_value / price(a))));
        backups.insert(
            l,
            v.into_iter()
                .take(5)
                .map(|s| Bid { player: s.clone(), bid: price(s), market_price: price(s), win_prob: win_prob(s, m, price(s)) })
                .collect(),
        );
    }
    let engaged: f64 = bids.iter().map(|b| b.bid).sum();
    BidPlan {
        feasible: res.feasible,
        bids,
        backups,
        needs,
        budget_left,
        reserve: budget_left - engaged,
    }
}

// ---------------------------------------------------------------- compo

pub const FORMATIONS: [(&str, [u32; 3]); 7] = [
    ("3-4-3", [3, 4, 3]),
    ("3-5-2", [3, 5, 2]),
    ("4-3-3", [4, 3, 3]),
    ("4-4-2", [4, 4, 2]),
    ("4-5-1", [4, 5, 1]),
    ("5-3-2", [5, 3, 2]),
    ("5-4-1", [5, 4, 1]),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lineup {
    pub formation: String,
    pub xi: HashMap<Line, Vec<Scored>>,
    pub bench: Vec<Scored>,
    /// id du capitaine conseillé (+0,5, hors gardien, REGLES §6)
    pub captain: Option<String>,
    pub total: f64,
    pub missing: u32,
    /// changements tactiques conseillés (REGLES §4.1)
    pub subs: Vec<TacticalSub>,
    /// atouts classés par gain attendu, en points de note (REGLES §7)
    pub bonuses: Vec<BonusTip>,
}

/// « `player_in` entre à la place de `player_out` si la note de `player_out` est < `below` ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TacticalSub {
    pub player_in: String,
    pub player_out: String,
    pub below: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BonusTip {
    pub name: &'static str,
    pub gain: f64,
    /// joueur visé (McDo+)
    pub target: Option<String>,
}

/// Jusqu'à 6 changements, jamais sur le gardien, remplaçant du même poste (REGLES §4.1).
/// Le remplaçant entre si le titulaire fait moins que ce que le remplaçant devrait faire,
/// en comptant les bonus perdus en sortant : défense (titulaires seulement, §2) et capitaine (§6).
/// Le seuil se compare à la note brute (§7), arrondi à 0,5 en dessous, puis relevé d'un point :
/// la simulation de matchs (`tests::simulation`, 2026/27) donne +0,09 pt par match avec +1,
/// moins avec +0,5 ou +1,5.
fn tactical_subs(xi: &HashMap<Line, Vec<Scored>>, bench: &[Scored], captain: Option<&str>) -> Vec<TacticalSub> {
    let def = defense_bonus(xi[&Line::D].len() as u32);
    let lost = |s: &Scored| {
        (if s.line == Line::D { def } else { 0.0 }) + if captain == Some(s.p.id.as_str()) { 0.5 } else { 0.0 }
    };
    let mut subs = Vec::new();
    for l in [Line::D, Line::M, Line::A] {
        let mut starters: Vec<&Scored> = xi[&l].iter().collect();
        starters.sort_by(|a, b| (a.next_index + lost(a)).total_cmp(&(b.next_index + lost(b))));
        // le banc est déjà rangé du meilleur au moins bon dans chaque ligne
        for (b, s) in bench.iter().filter(|b| b.line == l).zip(starters) {
            subs.push(TacticalSub {
                player_in: b.p.id.clone(),
                player_out: s.p.id.clone(),
                below: ((b.next_index - lost(s)) * 2.0).floor() / 2.0 + 1.0,
            });
        }
    }
    subs.truncate(6);
    subs
}

/// Atouts conseillables, avec un gain provisoire en points de note : `rank_bonuses` le remplace par
/// le gain en points par match (REGLES §7).
fn bonus_tips(xi: &HashMap<Line, Vec<Scored>>, captain: Option<&str>) -> Vec<BonusTip> {
    let starters = || xi.values().flatten();
    // McDo+ : +1 à un titulaire de champ, pas le capitaine, perdu s'il ne joue pas
    let mcdo = starters()
        .filter(|s| s.line != Line::G && captain != Some(s.p.id.as_str()))
        .max_by(|a, b| a.play_prob.total_cmp(&b.play_prob).then(a.next_index.total_cmp(&b.next_index)));
    let mut tips = vec![
        BonusTip { name: "Zahia", gain: round2(0.5 * starters().map(|s| s.play_prob).sum::<f64>()), target: None },
        BonusTip { name: "Cheat code 18-26", gain: 5.0, target: None },
        BonusTip { name: "Suarez", gain: 1.0, target: None },
    ];
    if let Some(s) = mcdo {
        tips.push(BonusTip { name: "McDo+", gain: round2(s.play_prob), target: Some(s.p.id.clone()) });
    }
    tips.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    tips
}

/// Bonus défense par défenseur titulaire (REGLES §2) : +0 à 3, +0,5 à 4, +1 à 5.
pub fn defense_bonus(defenders: u32) -> f64 {
    match defenders {
        4 => 0.5,
        5 => 1.0,
        _ => 0.0,
    }
}

/// Note d'un Rotaldo (poste vide, REGLES §4.1).
const ROTALDO: f64 = 2.5;

/// Glouton par ligne : optimal ici puisque les lignes sont indépendantes.
pub fn best_lineup(squad: &[Scored], formation: &str, bench_size: usize) -> Option<Lineup> {
    let [d, m, a] = FORMATIONS.iter().find(|(f, _)| *f == formation)?.1;
    let need = HashMap::from([(Line::G, 1), (Line::D, d), (Line::M, m), (Line::A, a)]);
    let mut sorted: Vec<&Scored> = squad.iter().filter(|s| s.available).collect();
    sorted.sort_by(|x, y| lineup_score(y).total_cmp(&lineup_score(x)));
    let mut xi: HashMap<Line, Vec<Scored>> = Line::ALL.iter().map(|l| (*l, vec![])).collect();
    let mut used = HashSet::new();
    for s in &sorted {
        let slot = xi.get_mut(&s.line).unwrap();
        if (slot.len() as u32) < need[&s.line] {
            slot.push((*s).clone());
            used.insert(s.p.id.clone());
        }
    }
    let rest: Vec<&Scored> = sorted
        .iter()
        .copied()
        .filter(|s| !used.contains(&s.p.id))
        .collect();
    // Banc (REGLES §4.1) : 1 G, puis au moins un D, un M et un A, car un remplaçant
    // ne couvre que son poste ou un poste plus offensif (un D est seul à couvrir un D).
    let mut bench: Vec<&Scored> = Vec::new();
    for l in Line::ALL {
        bench.extend(rest.iter().find(|s| s.line == l));
    }
    for s in rest.iter().filter(|s| s.line != Line::G) {
        if bench.len() >= bench_size {
            break;
        }
        if !bench.iter().any(|b| b.p.id == s.p.id) {
            bench.push(s);
        }
    }
    bench.truncate(bench_size);
    // l'ordre du banc compte : premier remplaçant du poste d'abord
    bench.sort_by(|a, b| a.line.cmp(&b.line).then(lineup_score(b).total_cmp(&lineup_score(a))));
    let bench: Vec<Scored> = bench.into_iter().cloned().collect();

    let missing: u32 = Line::ALL.iter().map(|l| need[l] - xi[l].len() as u32).sum();
    let captain = xi
        .iter()
        .filter(|(l, _)| **l != Line::G)
        .flat_map(|(_, v)| v)
        .max_by(|a, b| lineup_score(a).total_cmp(&lineup_score(b)))
        .map(|s| s.p.id.clone());
    let total = xi.values().flatten().map(lineup_score).sum::<f64>()
        + missing as f64 * ROTALDO
        + defense_bonus(d) * xi[&Line::D].len() as f64
        + if captain.is_some() { 0.5 } else { 0.0 };
    let subs = tactical_subs(&xi, &bench, captain.as_deref());
    let bonuses = bonus_tips(&xi, captain.as_deref());
    Some(Lineup {
        formation: formation.into(),
        xi,
        bench,
        captain,
        total: round2(total),
        missing,
        subs,
        bonuses,
    })
}

impl Lineup {
    /// La compo telle qu'on la saisit sur MPG, pour le moteur de match.
    pub fn compo(&self) -> crate::sim::Compo {
        crate::sim::Compo {
            xi: Line::ALL.iter().flat_map(|l| self.xi[l].iter().map(move |s| (*l, s.p.id.clone()))).collect(),
            bench: self.bench.iter().map(|s| (s.line, s.p.id.clone())).collect(),
            captain: self.captain.clone(),
            subs: self.subs.iter().map(|t| (t.player_in.clone(), t.player_out.clone(), t.below)).collect(),
            def_bonus: defense_bonus(self.xi[&Line::D].len() as u32),
            atout: None,
        }
    }
}

/// Dispositif choisi en simulant des matchs contre un adversaire type (`sim::expected_points`) :
/// les buts MPG dépendent des lignes adverses franchies, pas seulement de la somme des notes.
/// Simulation 2026/27 : +0,06 pt par match face au choix par somme. Choisir aussi les joueurs
/// et le capitaine par simulation n'ajoute que +0,01 (dans le bruit) pour 4 fois plus de calcul.
pub fn best_formation_sim(squad: &[Scored], n: usize, mode: crate::sim::Mode) -> Lineup {
    best_formation_vs(squad, n, mode, &[])
}

/// Comme `best_formation_sim`, contre le onze adverse `opp` s'il est connu (11 joueurs).
pub fn best_formation_vs(squad: &[Scored], n: usize, mode: crate::sim::Mode, opp: &[Scored]) -> Lineup {
    let seed = squad_seed(squad);
    FORMATIONS
        .iter()
        .filter_map(|(f, _)| best_lineup(squad, f, 7))
        .map(|l| (crate::sim::expected_points_vs(&l.compo(), squad, n, seed, mode, opp), l))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("au moins une formation")
        .1
}

/// Graine tirée des ids de l'effectif : même effectif, mêmes matchs tirés.
fn squad_seed(squad: &[Scored]) -> u64 {
    squad.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, s| s.p.id.bytes().fold(h, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}

/// Gain de chaque atout en points par match, par simulation de la compo avec et sans l'atout,
/// sur les mêmes matchs tirés (REGLES §7). Rejoué sur 13 200 matchs 2026/27 (`tests::simulation`, ATOUTS=1) :
/// Zahia +0,31, Cheat code +0,23, Suarez +0,14 pt par match. McDo+ vise le joueur de champ dont le +1
/// rapporte le plus en simulation : +0,115, contre +0,059 sur le titulaire le plus sûr de jouer
/// et +0,031 sur le meilleur attaquant.
pub fn rank_bonuses(l: &mut Lineup, squad: &[Scored], n: usize, opp: &[Scored]) {
    use crate::sim::{Atout, Mode, expected_points_vs};
    let seed = squad_seed(squad);
    let compo = l.compo();
    let base = expected_points_vs(&compo, squad, n, seed, Mode::Ligue, opp);
    let with = |a: Atout| {
        let mut c = compo.clone();
        c.atout = Some(a);
        expected_points_vs(&c, squad, n, seed, Mode::Ligue, opp)
    };
    let mcdo = l
        .xi
        .iter()
        .filter(|(ln, _)| **ln != Line::G)
        .flat_map(|(_, v)| v)
        .filter(|s| l.captain.as_deref() != Some(s.p.id.as_str()))
        .map(|s| (with(Atout::McDo(s.p.id.clone())), s.p.id.clone()))
        .max_by(|x, y| x.0.total_cmp(&y.0));
    for b in &mut l.bonuses {
        if let (Some((_, id)), "McDo+") = (&mcdo, b.name) {
            b.target = Some(id.clone());
        }
        let a = match b.name {
            "Zahia" => Some(Atout::Zahia),
            "Suarez" => Some(Atout::Suarez),
            "Cheat code 18-26" => Some(Atout::Cheat),
            _ => b.target.clone().map(Atout::McDo),
        };
        b.gain = round2(a.map_or(base, with) - base);
    }
    l.bonuses.sort_by(|a, b| b.gain.total_cmp(&a.gain));
}

/// Dispositif à la plus grosse somme d'indices (ancien choix, gardé comme référence de la simulation).
#[cfg_attr(not(test), allow(dead_code))]
pub fn best_formation(squad: &[Scored]) -> Lineup {
    FORMATIONS
        .iter()
        .filter_map(|(f, _)| best_lineup(squad, f, 7))
        .max_by(|a, b| a.total.total_cmp(&b.total))
        .expect("au moins une formation")
}
