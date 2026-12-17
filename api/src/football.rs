//! football-data.org (plan gratuit : 10 requêtes/min) : classement, calendrier, probabilités.

use crate::db::{Db, MatchDoc, TeamDoc};
use crate::domain::*;
use crate::ingest::norm;
use crate::scoring::{TeamForm, win_probabilities};
use anyhow::{Result, bail};
use bson::doc;
use chrono::{DateTime, Duration, Utc};
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;
use tokio::sync::Mutex;

/// Codes club MPG → morceaux de nom football-data. À compléter pour PL et Liga
/// (GET /api/{league}/teams/unmapped liste ce qui manque).
fn aliases(l: League) -> &'static [(&'static str, &'static [&'static str])] {
    match l {
        League::L1 => &[
            ("PSG", &["paris saint germain", "paris sg"]),
            ("OM", &["marseille"]),
            ("PFC", &["paris fc"]),
            ("OL", &["lyon", "lyonnais"]),
            ("ASM", &["monaco"]),
            ("REN", &["rennes", "rennais"]),
            ("LIL", &["lille"]),
            ("FCL", &["lorient"]),
            ("BRE", &["brest"]),
            ("RCL", &["lens"]),
            ("NIC", &["nice"]),
            ("STR", &["strasbourg"]),
            ("TFC", &["toulouse"]),
            ("AJA", &["auxerre"]),
            ("HAC", &["havre"]),
            ("SCO", &["angers"]),
            ("LEM", &["le mans"]),
            ("TRO", &["troyes"]),
        ],
        League::PL | League::LIGA => &[],
    }
}

pub fn mpg_code_for(l: League, name: &str, short: &str, tla: &str) -> String {
    let hay = format!(" {} {} ", norm(name), norm(short));
    for (code, keys) in aliases(l) {
        if keys.iter().any(|k| hay.contains(&format!(" {}", norm(k)))) {
            return code.to_string();
        }
    }
    tla.to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FdTeam {
    id: i64,
    name: String,
    #[serde(default)]
    short_name: Option<String>,
    #[serde(default)]
    tla: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FdRow {
    position: i64,
    team: FdTeam,
    played_games: i64,
    points: i64,
    goal_difference: i64,
    form: Option<String>,
}
#[derive(Deserialize)]
struct FdStanding {
    #[serde(rename = "type")]
    kind: String,
    table: Vec<FdRow>,
}
#[derive(Deserialize)]
struct FdStandings {
    standings: Vec<FdStanding>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FdMatch {
    id: i64,
    utc_date: DateTime<Utc>,
    status: String,
    matchday: Option<i64>,
    home_team: FdTeam,
    away_team: FdTeam,
    score: FdScore,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FdScore {
    full_time: FdFull,
}
#[derive(Deserialize)]
struct FdFull {
    home: Option<i64>,
    away: Option<i64>,
}
#[derive(Deserialize)]
struct FdMatches {
    matches: Vec<FdMatch>,
}

pub struct FootballData {
    http: reqwest::Client,
    token: String,
    last: Mutex<Option<Instant>>,
}

impl FootballData {
    pub fn new(token: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            token,
            last: Mutex::new(None),
        }
    }

    async fn get<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T> {
        if self.token.is_empty() {
            bail!("FOOTBALL_DATA_TOKEN manquant");
        }
        for _ in 0..3 {
            {
                // une requête toutes les 6,5 s pour rester sous 10/min
                let mut last = self.last.lock().await;
                if let Some(t) = *last {
                    let wait = std::time::Duration::from_millis(6500).saturating_sub(t.elapsed());
                    tokio::time::sleep(wait).await;
                }
                *last = Some(Instant::now());
            }
            let res = self
                .http
                .get(format!("https://api.football-data.org/v4{path}"))
                .header("X-Auth-Token", &self.token)
                .send()
                .await?;
            if res.status().as_u16() == 429 {
                tracing::warn!("football-data 429, nouvelle tentative dans 60 s");
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                continue;
            }
            if !res.status().is_success() {
                bail!("football-data {} sur {path}", res.status());
            }
            return Ok(res.json().await?);
        }
        bail!("football-data : trop de 429")
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
pub struct NextRound {
    pub matchday: Option<i64>,
    pub matches: Vec<RoundMatch>,
}

/// Classement + matchs de -7 à +21 jours.
pub async fn refresh(db: &Db, fd: &FootballData, l: League) -> Result<serde_json::Value> {
    let st: FdStandings = fd
        .get(&format!("/competitions/{}/standings", l.fd_code()))
        .await?;
    let table = st
        .standings
        .into_iter()
        .find(|s| s.kind == "TOTAL")
        .map(|s| s.table)
        .unwrap_or_default();
    for r in &table {
        let short = r.team.short_name.clone().unwrap_or_default();
        let tla = r.team.tla.clone().unwrap_or_default();
        let prev = db
            .teams
            .find_one(doc! {"league": l.code(), "fdId": r.team.id})
            .await?;
        let locked = prev.as_ref().is_some_and(|t| t.mpg_code_locked);
        let t = TeamDoc {
            league: l,
            fd_id: r.team.id,
            mpg_code: if locked {
                prev.unwrap().mpg_code
            } else {
                mpg_code_for(l, &r.team.name, &short, &tla)
            },
            mpg_code_locked: locked,
            name: r.team.name.clone(),
            short_name: short,
            tla,
            position: r.position,
            played: r.played_games,
            points: r.points,
            goal_diff: r.goal_difference,
            form: r.form.clone().unwrap_or_default(),
        };
        db.teams
            .replace_one(doc! {"league": l.code(), "fdId": t.fd_id}, &t)
            .upsert(true)
            .await?;
    }
    let now = Utc::now();
    let (from, to) = (
        (now - Duration::days(7)).format("%Y-%m-%d"),
        (now + Duration::days(21)).format("%Y-%m-%d"),
    );
    let ms: FdMatches = fd
        .get(&format!(
            "/competitions/{}/matches?dateFrom={from}&dateTo={to}",
            l.fd_code()
        ))
        .await?;
    for m in &ms.matches {
        let d = MatchDoc {
            fd_id: m.id,
            league: l,
            matchday: m.matchday.unwrap_or(0),
            utc_date: m.utc_date,
            status: m.status.clone(),
            home_fd_id: m.home_team.id,
            away_fd_id: m.away_team.id,
            home_name: m.home_team.name.clone(),
            away_name: m.away_team.name.clone(),
            home_goals: m.score.full_time.home,
            away_goals: m.score.full_time.away,
        };
        db.matches
            .replace_one(doc! {"fdId": d.fd_id}, &d)
            .upsert(true)
            .await?;
    }
    tracing::info!(
        "{} : {} équipes, {} matchs",
        l.code(),
        table.len(),
        ms.matches.len()
    );
    Ok(serde_json::json!({"teams": table.len(), "matches": ms.matches.len()}))
}

pub async fn standings(db: &Db, l: League) -> Result<Vec<TeamDoc>> {
    let mut v: Vec<TeamDoc> = db
        .teams
        .find(doc! {"league": l.code()})
        .await?
        .try_collect()
        .await?;
    v.sort_by_key(|t| t.position);
    Ok(v)
}

/// Prochaine journée : premier matchday dont un match n'est pas encore joué.
pub async fn next_round(db: &Db, l: League) -> Result<NextRound> {
    let since = bson::DateTime::from_chrono(Utc::now() - Duration::hours(3));
    let next = db
        .matches
        .find_one(doc! {"league": l.code(), "status": {"$in": ["SCHEDULED", "TIMED", "POSTPONED"]}, "utcDate": {"$gte": since}})
        .sort(doc! {"utcDate": 1})
        .await?;
    let Some(next) = next else {
        return Ok(NextRound {
            matchday: None,
            matches: vec![],
        });
    };
    let list: Vec<MatchDoc> = db
        .matches
        .find(doc! {"league": l.code(), "matchday": next.matchday})
        .sort(doc! {"utcDate": 1})
        .await?
        .try_collect()
        .await?;
    let teams: HashMap<i64, TeamDoc> = standings(db, l)
        .await?
        .into_iter()
        .map(|t| (t.fd_id, t))
        .collect();
    let form = |id: i64| {
        teams.get(&id).filter(|t| t.played > 0).map_or(
            TeamForm {
                ppg: 1.35,
                gdpg: 0.0,
            },
            |t| TeamForm {
                ppg: t.points as f64 / t.played as f64,
                gdpg: t.goal_diff as f64 / t.played as f64,
            },
        )
    };
    let matches = list
        .into_iter()
        .map(|m| {
            let (home, draw, away) =
                win_probabilities(form(m.home_fd_id), form(m.away_fd_id), 0.35);
            RoundMatch {
                home_code: teams.get(&m.home_fd_id).map(|t| t.mpg_code.clone()),
                away_code: teams.get(&m.away_fd_id).map(|t| t.mpg_code.clone()),
                probs: Probs { home, draw, away },
                m,
            }
        })
        .collect();
    Ok(NextRound {
        matchday: Some(next.matchday),
        matches,
    })
}

/// Contexte de match par code club MPG, utilisé par le scoring.
pub async fn fixture_contexts(db: &Db, l: League) -> Result<HashMap<String, FixtureContext>> {
    let mut out = HashMap::new();
    for m in next_round(db, l).await?.matches {
        if let Some(c) = &m.home_code {
            out.insert(
                c.clone(),
                FixtureContext {
                    win_prob: m.probs.home,
                    home: true,
                },
            );
        }
        if let Some(c) = &m.away_code {
            out.insert(
                c.clone(),
                FixtureContext {
                    win_prob: m.probs.away,
                    home: false,
                },
            );
        }
    }
    Ok(out)
}
