//! MPG Stats (https://backend.mpgstats.fr/leagues/{slug}.json, public) : joueurs, cotes,
//! blessures, prix d'enchères, clubs, classement et calendrier des 7 championnats MPG.
//! Le JSON a des clés abrégées, décodées ci-dessous. Une seule requête par championnat.

use crate::db::{Db, MatchDoc, TeamDoc};
use crate::domain::*;
use crate::ingest::player_id;
use crate::scoring::{TeamForm, win_probabilities};
use anyhow::{Context, Result, bail};
use bson::doc;
use chrono::{DateTime, Duration, Utc};
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
struct Dump {
    #[serde(rename = "mL")]
    meta: Meta,
    c: Vec<Club>,
    p: Vec<Player>,
    e: Vec<Event>,
}
#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "aS")]
    season: Season,
}
#[derive(Deserialize)]
struct Season {
    i: i64,
    /// clubs de la saison
    #[serde(default)]
    c: Vec<i64>,
    #[serde(rename = "cD")]
    current: Option<CurrentDay>,
}
#[derive(Deserialize)]
struct CurrentDay {
    /// dernière journée jouée
    d: i64,
}
#[derive(Deserialize)]
struct Club {
    i: i64,
    n: String,
    /// code MPG (OM, PSG…)
    a: String,
    /// logo 128 px
    #[serde(default)]
    ls: Option<String>,
    /// maillot : fin du chemin sous image.mpg/jersey/ (ex. 2026/1/920.png)
    #[serde(default)]
    j: Option<String>,
    #[serde(default)]
    s: ClubStats,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct ClubStats {
    pl: i64,
    p: i64,
    #[serde(rename = "GA")]
    goal_diff: i64,
    #[serde(rename = "GS")]
    goals_for: i64,
}
#[derive(Deserialize)]
struct Event {
    i: i64,
    d: i64,
    #[serde(default)]
    s: i64,
    #[serde(rename = "dB")]
    date: i64,
    t1: i64,
    t2: i64,
    t1s: Option<i64>,
    t2s: Option<i64>,
    o: Option<Odds>,
}
#[derive(Deserialize)]
struct Odds {
    hc: Option<f64>,
    dc: Option<f64>,
    ac: Option<f64>,
}
#[derive(Deserialize)]
struct Player {
    /// id MPG du joueur
    #[serde(default)]
    k: Option<i64>,
    n: String,
    f: Option<String>,
    fp: String,
    c: i64,
    /// cote MPG
    r: Option<f64>,
    #[serde(default)]
    s: Stats,
    #[serde(default)]
    p: Vec<Perf>,
    #[serde(default)]
    fo: Vec<Absence>,
    a: Option<Auction>,
    /// changements de cote : date, ancienne et nouvelle cote (sert au backtest)
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    rh: Vec<CoteChange>,
}
#[derive(Deserialize)]
#[cfg_attr(not(test), allow(dead_code))]
struct CoteChange {
    d: i64,
    f: f64,
    t: f64,
}
/// Saison en cours ; préfixe O = saison passée, S = série récente.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Stats {
    a: f64,
    n: u32,
    g: u32,
    /// titularisations / matchs du club
    tn: f64,
}
#[derive(Deserialize)]
struct Perf {
    /// absente quand le joueur n'a pas été noté
    n: Option<f64>,
    e: i64,
    #[serde(rename = "D")]
    day: i64,
    /// 1 = entré en jeu
    #[serde(default)]
    s: u8,
    #[serde(default)]
    g: u32,
    /// CSC, lu par la simulation
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    a: u32,
}
/// Absence prévue sur un match : I blessé, S suspendu, H hors groupe.
#[derive(Deserialize)]
struct Absence {
    t: String,
    #[serde(default)]
    d: String,
    #[serde(rename = "dE")]
    until: Option<i64>,
    e: i64,
}
/// Stats d'enchères MPG Stats, clés suffixées par la taille de ligue : `Q26` = médiane en ligue de 6,
/// `BR16` = taux d'achat au tour 1 en ligue de 6 ; suffixe `a` ou rien = toutes tailles.
#[derive(Deserialize)]
struct Auction(HashMap<String, serde_json::Value>);

impl Auction {
    fn get(&self, k: &str) -> Option<f64> {
        self.0.get(k).and_then(|v| v.as_f64()).filter(|x| *x > 0.0)
    }
    /// prix moyen payé
    fn avg(&self) -> Option<f64> {
        self.get("a")
    }
    /// Loi des prix pour une taille (0 = toutes), None sous 20 achats ou sans médiane ni Q3.
    fn law(&self, size: u32) -> Option<PriceLaw> {
        let k = |base: &str, all: &str| if size == 0 { self.get(all) } else { self.get(&format!("{base}{size}")) };
        let n = k("n", "n")? as u32;
        let (q2, q3) = (k("Q2", "Q2a")?, k("Q3", "Q3a")?);
        if n < 20 || q3 < q2 {
            return None;
        }
        let min = k("m", "m").unwrap_or(q2).min(q2);
        let max = k("M", "M").unwrap_or(q3).max(q3);
        let q1 = k("Q1", "Q1a").unwrap_or(min).clamp(min, q2);
        // pas de 10e ni de 90e centile par taille : ceux de toutes tailles, à l'échelle de la médiane
        let scale = self.get("Q2a").map_or(1.0, |all| q2 / all);
        let d1 = self.get("D1a").map_or(min, |x| x * scale).clamp(min, q1);
        let d9 = k("D9", "D9a").unwrap_or(q3).clamp(q3, max);
        let br1 = k("BR1", "BR1").unwrap_or(0.0) / 100.0;
        Some(PriceLaw { n, q: [min, d1, q1, q2, q3, d9, max], br1: br1.clamp(0.0, 1.0) })
    }
    fn laws(&self) -> Option<[Option<PriceLaw>; 4]> {
        let l = [self.law(0), self.law(6), self.law(8), self.law(10)];
        l.iter().any(Option::is_some).then_some(l)
    }
}

pub struct Parsed {
    pub players: Vec<PlayerStats>,
    pub teams: Vec<TeamDoc>,
    pub matches: Vec<MatchDoc>,
}

/// (moyenne, matchs notés) de la saison précédente du joueur dans ce championnat.
/// Les champs `Oa`/`On` de MPG Stats cumulent saison passée et saison en cours : inutilisables.
fn prev_season(p: &Player, season_of: &HashMap<i64, i64>, current: i64) -> (Option<f64>, u32) {
    let past = |x: &&Perf| season_of.get(&x.e).copied().filter(|s| *s < current);
    let Some(last) = p.p.iter().filter_map(|x| past(&x)).max() else { return (None, 0) };
    let notes: Vec<f64> = p.p.iter().filter(|x| past(x) == Some(last)).filter_map(|x| x.n).collect();
    if notes.is_empty() {
        return (None, 0);
    }
    (Some(notes.iter().sum::<f64>() / notes.len() as f64), notes.len() as u32)
}

fn ts(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(s, 0).unwrap_or_default()
}

/// "7.5" + une étoile par but, entre parenthèses si entré en jeu (format du front).
fn note_str(p: &Perf, note: f64) -> String {
    let n = format!("{note}{}", "*".repeat(p.g as usize));
    if p.s == 1 { format!("({n})") } else { n }
}

fn injury_str(a: &Absence, now: DateTime<Utc>) -> Option<String> {
    let d = a.d.trim();
    match a.t.as_str() {
        "S" => Some("Suspendu".into()),
        "H" => Some(if d.is_empty() || d == "Hors groupe" { "Hors groupe".into() } else { format!("Hors groupe ({d})") }),
        "I" => {
            let low = d.to_lowercase();
            if low.contains("reprise") || low.contains("dans le groupe") {
                return Some(format!("Incertain ({d})"));
            }
            // sans motif (« », « B », « R ») : 408 sur 408 ont joué dans le backtest 2026/27
            if d.len() < 3 {
                return Some("Incertain (blessure non précisée)".into());
            }
            // la durée restante fait passer le joueur indisponible (motif « sem. » du scoring)
            let weeks = a.until.map_or(1, |u| ((ts(u) - now).num_days() + 6).div_euclid(7).max(1));
            Some(format!("{d} ({weeks} sem.)"))
        }
        _ => None,
    }
}

pub fn parse(bytes: &[u8], l: League, now: DateTime<Utc>) -> Result<Parsed> {
    let d: Dump = serde_json::from_slice(bytes).context("JSON MPG Stats illisible")?;
    let season = &d.meta.season;
    let clubs: HashMap<i64, &Club> = d.c.iter().map(|c| (c.i, c)).collect();
    let ids: Vec<i64> = if season.c.is_empty() {
        d.p.iter().map(|p| p.c).collect::<HashSet<_>>().into_iter().collect()
    } else {
        season.c.clone()
    };
    // codes club uniques dans le championnat (la Ligue Super mélange BRE Brest et BRE Brentford)
    let mut codes: HashMap<i64, String> = HashMap::new();
    let mut taken = HashSet::new();
    for id in &ids {
        let Some(c) = clubs.get(id) else { continue };
        let mut code = c.a.clone();
        let mut k = 2;
        while !taken.insert(code.clone()) {
            code = format!("{}{k}", c.a);
            k += 1;
        }
        codes.insert(*id, code);
    }

    let mut teams: Vec<TeamDoc> = ids
        .iter()
        .filter_map(|id| {
            let c = clubs.get(id)?;
            Some(TeamDoc {
                league: l,
                club_id: c.i,
                name: c.n.clone(),
                short_name: c.n.clone(),
                mpg_code: codes[id].clone(),
                logo: c.ls.clone(),
                position: 0,
                played: c.s.pl,
                points: c.s.p,
                goal_diff: c.s.goal_diff,
                goals_for: c.s.goals_for,
            })
        })
        .collect();
    teams.sort_by_key(|t| (-t.points, -t.goal_diff, -t.goals_for));
    for (i, t) in teams.iter_mut().enumerate() {
        t.position = i as i64 + 1;
    }

    let name = |id: i64| clubs.get(&id).map_or(String::new(), |c| c.n.clone());
    let matches: Vec<MatchDoc> = d
        .e
        .iter()
        .filter(|e| e.s == season.i)
        .map(|e| MatchDoc {
            id: e.i,
            league: l,
            matchday: e.d,
            utc_date: ts(e.date),
            status: if e.t1s.is_some() { "FINISHED" } else { "SCHEDULED" }.into(),
            home_club_id: e.t1,
            away_club_id: e.t2,
            home_name: name(e.t1),
            away_name: name(e.t2),
            home_goals: e.t1s,
            away_goals: e.t2s,
            odds: e.o.as_ref().and_then(|o| Some([o.hc?, o.dc?, o.ac?])),
        })
        .collect();

    // prochain match de chaque club : c'est sur lui que portent les absences
    let mut next: HashMap<i64, (DateTime<Utc>, i64)> = HashMap::new();
    for m in matches.iter().filter(|m| m.status == "SCHEDULED" && m.utc_date > now - Duration::hours(3)) {
        for club in [m.home_club_id, m.away_club_id] {
            let e = next.entry(club).or_insert((m.utc_date, m.id));
            if m.utc_date < e.0 {
                *e = (m.utc_date, m.id);
            }
        }
    }
    let season_events: HashSet<i64> = matches.iter().map(|m| m.id).collect();
    let last_day = season.current.as_ref().map_or(0, |c| c.d);

    let season_of: HashMap<i64, i64> = d.e.iter().map(|e| (e.i, e.s)).collect();
    let mut club_played: HashMap<i64, u32> = HashMap::new();
    for m in matches.iter().filter(|m| m.status == "FINISHED") {
        *club_played.entry(m.home_club_id).or_default() += 1;
        *club_played.entry(m.away_club_id).or_default() += 1;
    }
    let mut seen = HashSet::new();
    let players = d
        .p
        .iter()
        .filter_map(|p| {
            let cote = p.r?;
            let position = Position::parse(&p.fp)?;
            let club = codes.get(&p.c)?.clone();
            let club_logo = clubs.get(&p.c).and_then(|c| c.ls.clone());
            let club_jersey = clubs.get(&p.c).and_then(|c| c.j.as_ref()).map(|j| format!("https://s3.eu-west-1.amazonaws.com/image.mpg/jersey/{j}"));
            let name = format!("{} {}", p.f.as_deref().unwrap_or(""), p.n).trim().to_string();
            let id = player_id(l, &name);
            if !seen.insert(id.clone()) {
                return None;
            }
            let mut recent: Vec<&Perf> = p
                .p
                .iter()
                .filter(|x| season_events.contains(&x.e) && x.day > last_day - 5)
                .collect();
            recent.sort_by_key(|x| -x.day);
            let next_match = next.get(&p.c).map(|n| n.1);
            let injury = p
                .fo
                .iter()
                .filter(|a| Some(a.e) == next_match)
                .find_map(|a| injury_str(a, now));
            let (prev_avg_note, prev_nb_notes) = prev_season(p, &season_of, season.i);
            Some(PlayerStats {
                id,
                league: l,
                name,
                club,
                club_logo,
                club_jersey,
                position,
                cote,
                avg_note: p.s.a,
                nb_notes: p.s.n,
                prev_avg_note,
                prev_nb_notes,
                titu_rate: p.s.tn.clamp(0.0, 1.0),
                play_rate: (p.p.iter().filter(|x| season_events.contains(&x.e) && x.n.is_some()).count() as f64
                    / club_played.get(&p.c).copied().unwrap_or(0).max(1) as f64)
                    .min(1.0),
                goals: p.s.g,
                last_notes: recent.into_iter().filter_map(|x| Some(note_str(x, x.n?))).collect(),
                injury,
                news_flag: None,
                auction_avg: p.a.as_ref().and_then(Auction::avg),
                mpg_id: p.k,
                auction: p.a.as_ref().and_then(Auction::laws),
            })
        })
        .collect();
    Ok(Parsed { players, teams, matches })
}

/// Télécharge le championnat et remplace joueurs, clubs et calendrier en base.
pub async fn refresh(db: &Db, l: League) -> Result<serde_json::Value> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent("mpg-coach/1.0")
        .build()?;
    let url = format!("https://backend.mpgstats.fr/leagues/{}.json", l.mpgstats_slug());
    let bytes = http.get(&url).send().await?.error_for_status()?.bytes().await?;
    let d = parse(&bytes, l, Utc::now())?;
    if d.players.is_empty() || d.teams.is_empty() {
        bail!("MPG Stats {} : fichier sans joueurs ni clubs, base inchangée", l.code());
    }
    let ids: Vec<String> = d.players.iter().map(|p| p.id.clone()).collect();
    let (created, updated, cote_changes) = db.upsert_players(d.players, "mpgstats").await?;
    // joueurs partis du championnat
    let removed = db
        .players
        .delete_many(doc! {"league": l.code(), "id": {"$nin": &ids}})
        .await?
        .deleted_count;
    let (teams, matches) = (d.teams.len(), d.matches.len());
    db.teams.delete_many(doc! {"league": l.code()}).await?;
    db.teams.insert_many(d.teams).await?;
    db.matches.delete_many(doc! {"league": l.code()}).await?;
    if matches > 0 {
        db.matches.insert_many(d.matches).await?;
    }
    tracing::info!("{} : {} joueurs, {teams} clubs, {matches} matchs", l.code(), ids.len());
    Ok(serde_json::json!({
        "players": ids.len(), "created": created, "updated": updated, "coteChanges": cote_changes,
        "removed": removed, "teams": teams, "matches": matches,
    }))
}

#[derive(Debug, Serialize)]
pub struct Probs {
    pub home: f64,
    pub draw: f64,
    pub away: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundMatch {
    #[serde(flatten)]
    pub m: MatchDoc,
    pub home_code: Option<String>,
    pub away_code: Option<String>,
    pub probs: Probs,
}

#[derive(Debug, Serialize)]
pub struct NextRound {
    pub matchday: Option<i64>,
    pub matches: Vec<RoundMatch>,
}

pub async fn standings(db: &Db, l: League) -> Result<Vec<TeamDoc>> {
    let mut v: Vec<TeamDoc> = db.teams.find(doc! {"league": l.code()}).await?.try_collect().await?;
    v.sort_by_key(|t| t.position);
    Ok(v)
}

/// Prochaine journée : celle du premier match pas encore joué. Probabilités des
/// bookmakers quand elles existent, sinon modèle maison (points et différence de buts).
pub async fn next_round(db: &Db, l: League) -> Result<NextRound> {
    let since = bson::DateTime::from_chrono(Utc::now() - Duration::hours(3));
    let next = db
        .matches
        .find_one(doc! {"league": l.code(), "status": "SCHEDULED", "utcDate": {"$gte": since}})
        .sort(doc! {"utcDate": 1})
        .await?;
    let Some(next) = next else {
        return Ok(NextRound { matchday: None, matches: vec![] });
    };
    let list: Vec<MatchDoc> = db
        .matches
        .find(doc! {"league": l.code(), "matchday": next.matchday})
        .sort(doc! {"utcDate": 1})
        .await?
        .try_collect()
        .await?;
    let teams: HashMap<i64, TeamDoc> = standings(db, l).await?.into_iter().map(|t| (t.club_id, t)).collect();
    let form = |id: i64| {
        teams.get(&id).filter(|t| t.played > 0).map_or(TeamForm { ppg: 1.35, gdpg: 0.0 }, |t| TeamForm {
            ppg: t.points as f64 / t.played as f64,
            gdpg: t.goal_diff as f64 / t.played as f64,
        })
    };
    let matches = list
        .into_iter()
        .map(|m| {
            let (home, draw, away) = match m.odds {
                Some([h, d, a]) => (round2(h), round2(d), round2(a)),
                None => win_probabilities(form(m.home_club_id), form(m.away_club_id), 0.35),
            };
            RoundMatch {
                home_code: teams.get(&m.home_club_id).map(|t| t.mpg_code.clone()),
                away_code: teams.get(&m.away_club_id).map(|t| t.mpg_code.clone()),
                probs: Probs { home, draw, away },
                m,
            }
        })
        .collect();
    Ok(NextRound { matchday: Some(next.matchday), matches })
}

/// Contexte de match par code club MPG, utilisé par le scoring.
pub async fn fixture_contexts(db: &Db, l: League) -> Result<HashMap<String, FixtureContext>> {
    let mut out = HashMap::new();
    for m in next_round(db, l).await?.matches {
        if let Some(c) = &m.home_code {
            out.insert(c.clone(), FixtureContext { win_prob: m.probs.home, home: true });
        }
        if let Some(c) = &m.away_code {
            out.insert(c.clone(), FixtureContext { win_prob: m.probs.away, home: false });
        }
    }
    Ok(out)
}

#[cfg(test)]
/// Un joueur à la veille d'une journée passée : ce qu'on savait de lui, et ce qui s'est passé.
pub struct Sample {
    pub stats: PlayerStats,
    pub fx: Option<FixtureContext>,
    /// note réelle de la journée, None s'il n'a pas joué
    pub note: Option<f64>,
    pub day: i64,
    /// buts et CSC réels de la journée
    pub goals: u32,
    pub csc: u32,
}

#[cfg(test)]
/// Backtest : pour chaque journée à partir de `first_day`, reconstruit les stats de chaque
/// joueur avec les seuls matchs d'avant (pas de blessures connues), comme le ferait l'import.
pub fn backtest_samples(bytes: &[u8], l: League, first_day: i64) -> Result<Vec<Sample>> {
    backtest_samples_season(bytes, l, first_day, 0)
}

#[cfg(test)]
/// Pareil sur la saison `back` saisons avant la saison en cours. Seuls les joueurs encore
/// dans le championnat sont dans le JSON, et leur cote est celle d'aujourd'hui. Saison en cours : cote
/// du coup d'envoi de la journée (historique `rh`), lois de prix MPG Stats mises à la même échelle.
pub fn backtest_samples_season(bytes: &[u8], l: League, first_day: i64, back: i64) -> Result<Vec<Sample>> {
    let mut d: Dump = serde_json::from_slice(bytes).context("JSON MPG Stats illisible")?;
    // les matchs des saisons passées ont une journée négative (`D: -36` pour la J36)
    // ponytail: le club du joueur est celui d'aujourd'hui, faux pour les transférés de la saison passée
    for p in &mut d.p {
        for x in &mut p.p {
            x.day = x.day.abs();
        }
    }
    // les ids de saison ne se suivent pas : on remonte de `back` saisons complètes (≥ 300 matchs)
    let mut full: Vec<i64> = {
        let mut n: HashMap<i64, u32> = HashMap::new();
        for e in &d.e {
            *n.entry(e.s).or_default() += 1;
        }
        n.into_iter().filter(|(s, c)| *c >= 300 && *s < d.meta.season.i).map(|(s, _)| s).collect()
    };
    full.sort_unstable_by(|a, b| b.cmp(a));
    let season = if back == 0 { d.meta.season.i } else { full.get(back as usize - 1).copied().unwrap_or(0) };
    let events: HashMap<i64, &Event> = d.e.iter().filter(|e| e.s == season).map(|e| (e.i, e)).collect();
    let last = if back == 0 {
        d.meta.season.current.as_ref().map_or(0, |c| c.d)
    } else {
        events.values().map(|e| e.d).max().unwrap_or(0)
    };
    // probabilité de victoire comme en prod sans cotes : modèle maison sur le classement d'avant la journée
    let form = |club: i64, day: i64| {
        let (mut n, mut pts, mut gd) = (0.0, 0.0, 0.0);
        for e in events.values().filter(|e| e.d < day && (e.t1 == club || e.t2 == club)) {
            let (Some(h), Some(a)) = (e.t1s, e.t2s) else { continue };
            let (f, c) = if e.t1 == club { (h, a) } else { (a, h) };
            n += 1.0;
            pts += match f.cmp(&c) {
                std::cmp::Ordering::Greater => 3.0,
                std::cmp::Ordering::Equal => 1.0,
                _ => 0.0,
            };
            gd += (f - c) as f64;
        }
        if n == 0.0 { TeamForm { ppg: 1.35, gdpg: 0.0 } } else { TeamForm { ppg: pts / n, gdpg: gd / n } }
    };
    let mut win: HashMap<(i64, i64), FixtureContext> = HashMap::new();
    // match de chaque club à chaque journée : c'est sur lui que portent les absences annoncées
    let mut game: HashMap<(i64, i64), &Event> = HashMap::new();
    for e in events.values() {
        game.insert((e.t1, e.d), e);
        game.insert((e.t2, e.d), e);
    }
    for e in events.values().filter(|e| e.d >= first_day) {
        let (h, _, a) = win_probabilities(form(e.t1, e.d), form(e.t2, e.d), 0.35);
        win.insert((e.t1, e.d), FixtureContext { win_prob: h, home: true });
        win.insert((e.t2, e.d), FixtureContext { win_prob: a, home: false });
    }
    let season_of: HashMap<i64, i64> = d.e.iter().map(|e| (e.i, e.s)).collect();
    let mut out = vec![];
    for (i, p) in d.p.iter().enumerate() {
        let Some(position) = Position::parse(&p.fp) else { continue };
        let (prev_avg_note, prev_nb_notes) = prev_season(p, &season_of, season);
        let perfs: Vec<&Perf> = p.p.iter().filter(|x| events.contains_key(&x.e)).collect();
        let now_cote = p.r.unwrap_or(0.0);
        for day in first_day..=last {
            // cote au coup d'envoi de la journée : on défait les changements faits après
            let kickoff = events.values().filter(|e| e.d == day).map(|e| e.date).min().unwrap_or(i64::MAX);
            let mut rh: Vec<&CoteChange> = if back == 0 { p.rh.iter().filter(|c| c.d > kickoff).collect() } else { vec![] };
            rh.sort_by_key(|c| -c.d);
            let cote = rh.last().map_or(now_cote, |c| c.f);
            let k = if now_cote > 0.0 && cote > 0.0 { cote / now_cote } else { 1.0 };
            let mut before: Vec<&Perf> = perfs.iter().copied().filter(|x| x.day < day).collect();
            if before.is_empty() {
                continue;
            }
            before.sort_by_key(|x| -x.day);
            let notes: Vec<f64> = before.iter().filter_map(|x| x.n).collect();
            let club_matches = (day - 1).max(1) as f64;
            let stats = PlayerStats {
                id: i.to_string(),
                league: l,
                name: p.n.clone(),
                club: p.c.to_string(),
                club_logo: None,
                club_jersey: None,
                position,
                cote,
                avg_note: notes.iter().sum::<f64>() / notes.len().max(1) as f64,
                nb_notes: notes.len() as u32,
                prev_avg_note,
                prev_nb_notes,
                titu_rate: (before.iter().filter(|x| x.s != 1).count() as f64 / club_matches).min(1.0),
                play_rate: (notes.len() as f64 / club_matches).min(1.0),
                goals: before.iter().map(|x| x.g).sum(),
                last_notes: before
                    .iter()
                    .filter(|x| x.day >= day - 5)
                    .filter_map(|x| Some(note_str(x, x.n?)))
                    .collect(),
                // absence telle qu'annoncée la veille du match
                injury: game.get(&(p.c, day)).and_then(|e| {
                    p.fo.iter().filter(|a| a.e == e.i).find_map(|a| injury_str(a, ts(e.date - 86_400)))
                }),
                news_flag: None,
                auction_avg: p.a.as_ref().and_then(Auction::avg).map(|a| a * k),
                mpg_id: None,
                auction: p.a.as_ref().and_then(Auction::laws).map(|ls| {
                    ls.map(|l| l.map(|mut l| {
                        l.q.iter_mut().for_each(|q| *q *= k);
                        l
                    }))
                }),
            };
            let now = perfs.iter().find(|x| x.day == day);
            out.push(Sample {
                stats,
                fx: win.get(&(p.c, day)).copied(),
                note: now.and_then(|x| x.n),
                day,
                goals: now.map_or(0, |x| x.g),
                csc: now.map_or(0, |x| x.a),
            });
        }
    }
    Ok(out)
}
