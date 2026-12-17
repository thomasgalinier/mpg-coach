//! Routes HTTP (axum). Écritures protégées par l'en-tête x-admin-key si ADMIN_KEY est défini.

use crate::db::{Db, SaleDoc, SquadDoc};
use crate::domain::*;
use crate::football::{self, FootballData};
use crate::optimizer::*;
use crate::scoring::{DEFAULT_WEIGHTS, score};
use crate::{ingest, news};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use bson::doc;
use futures::TryStreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub struct AppState {
    pub db: Db,
    pub fd: FootballData,
    pub admin_key: String,
    pub extra_feeds: Vec<String>,
}
type S = State<Arc<AppState>>;

pub struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"message": self.1}))).into_response()
    }
}
impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(e: E) -> Self {
        let e = e.into();
        tracing::error!("{e:#}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}
fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}
type R<T = Value> = Result<Json<T>, ApiError>;

/// Les dates BSON sortent en JSON étendu ({"$date":{"$numberLong":"…"}}) : on les remet en ISO 8601.
fn iso<T: serde::Serialize>(v: &T) -> Result<Value, ApiError> {
    fn walk(v: &mut Value) {
        match v {
            Value::Object(m) => {
                if let Some(d) = m.get("$date") {
                    let ms = d
                        .get("$numberLong")
                        .and_then(Value::as_str)
                        .and_then(|s| s.parse::<i64>().ok())
                        .or_else(|| d.as_i64());
                    if let Some(dt) = ms.and_then(chrono::DateTime::from_timestamp_millis) {
                        *v = Value::String(dt.to_rfc3339());
                        return;
                    }
                }
                m.values_mut().for_each(walk);
            }
            Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    let mut j = serde_json::to_value(v)?;
    walk(&mut j);
    Ok(j)
}

fn league(s: &str) -> Result<League, ApiError> {
    League::parse(s).ok_or_else(|| bad(format!("Championnat inconnu : {s} (L1, PL, LIGA)")))
}
/// Valide un effectif reçu du front (taille et caractères).
pub(crate) fn check_squad(id: &str, name: &str, ids: &[String]) -> Result<(), ApiError> {
    let bad = |m: &str| Err(ApiError(StatusCode::BAD_REQUEST, m.into()));
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return bad("identifiant d'effectif invalide");
    }
    if name.trim().is_empty() || name.chars().count() > 60 {
        return bad("le nom doit faire 1 à 60 caractères");
    }
    if ids.len() > 80 || ids.iter().any(|i| i.len() > 80) {
        return bad("effectif trop grand");
    }
    Ok(())
}

async fn squads_list(State(st): S) -> R {
    let v: Vec<SquadDoc> = st.db.squads.find(doc! {}).await?.try_collect().await?;
    Ok(Json(json!(v)))
}

#[derive(Deserialize)]
struct SquadBody {
    league: League,
    name: String,
    #[serde(default)]
    ids: Vec<String>,
}

async fn squad_put(State(st): S, h: HeaderMap, Path(id): Path<String>, Json(b): Json<SquadBody>) -> R {
    admin(&st, &h)?;
    let name = b.name.trim().to_string();
    check_squad(&id, &name, &b.ids)?;
    let d = SquadDoc { id: id.clone(), league: b.league, name, ids: b.ids };
    st.db.squads.replace_one(doc! {"id": &id}, &d).upsert(true).await?;
    Ok(Json(json!(d)))
}

async fn squad_delete(State(st): S, h: HeaderMap, Path(id): Path<String>) -> R {
    admin(&st, &h)?;
    st.db.squads.delete_one(doc! {"id": id}).await?;
    Ok(Json(json!({"ok": true})))
}

fn admin(st: &AppState, h: &HeaderMap) -> Result<(), ApiError> {
    if st.admin_key.is_empty()
        || h.get("x-admin-key").and_then(|v| v.to_str().ok()) == Some(st.admin_key.as_str())
    {
        Ok(())
    } else {
        Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "clé admin invalide".into(),
        ))
    }
}

/// Joueurs notés avec le contexte de la prochaine journée.
async fn scored(st: &AppState, l: League) -> Result<Vec<Scored>, ApiError> {
    let fx = football::fixture_contexts(&st.db, l)
        .await
        .unwrap_or_default();
    Ok(st
        .db
        .players_of(l)
        .await?
        .into_iter()
        .map(|p| {
            let f = fx.get(&p.club).copied();
            score(p, f, &DEFAULT_WEIGHTS)
        })
        .collect())
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route(
            "/api/leagues",
            get(|| async {
                Json(League::ALL.map(|l| json!({"code": l.code(), "name": l.name()})))
            }),
        )
        .route("/api/squads", get(squads_list))
        .route("/api/squads/{id}", put(squad_put).delete(squad_delete))
        .route("/api/{league}/players", get(players))
        .route("/api/{league}/players/{id}/history", get(history))
        .route("/api/{league}/tournament", post(tournament))
        .route("/api/{league}/auction/plan", post(auction))
        .route("/api/{league}/auction/sales", post(sales))
        .route("/api/{league}/lineup", post(lineup))
        .route("/api/{league}/standings", get(standings))
        .route("/api/{league}/next-round", get(next_round))
        .route("/api/{league}/news", get(news_list))
        .route("/api/{league}/teams/unmapped", get(unmapped))
        .route("/api/{league}/teams/{fd_id}/code", post(set_code))
        .route("/api/{league}/import", post(import))
        .route("/api/{league}/refresh", post(refresh))
        .with_state(state)
}

async fn players(State(st): S, Path(l): Path<String>) -> R<Vec<Scored>> {
    Ok(Json(scored(&st, league(&l)?).await?))
}

async fn history(State(st): S, Path((_, id)): Path<(String, String)>) -> R {
    let d = st
        .db
        .players
        .find_one(doc! {"id": &id})
        .await?
        .ok_or(ApiError(StatusCode::NOT_FOUND, "joueur inconnu".into()))?;
    Ok(Json(
        json!({"name": d.stats.name, "coteHistory": d.cote_history.iter().map(|c| json!({"date": c.date.to_rfc3339(), "cote": c.cote})).collect::<Vec<_>>()}),
    ))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct TournamentBody {
    budget: Option<f64>,
    rules: Option<SquadRules>,
    locked: Vec<String>,
    excluded: Vec<String>,
    max_per_club: u32,
}

async fn tournament(
    State(st): S,
    Path(l): Path<String>,
    Json(b): Json<TournamentBody>,
) -> R<SquadResult> {
    let pool = scored(&st, league(&l)?).await?;
    let rules = b.rules.unwrap_or_default();
    // le calcul est CPU : on le sort du runtime async
    let res = tokio::task::spawn_blocking(move || {
        optimize_squad(SquadInput {
            pool: &pool,
            budget: b.budget.unwrap_or(500.0),
            rules: &rules,
            price: &|s| s.p.cote,
            locked: &b.locked,
            excluded: &b.excluded,
            max_per_club: b.max_per_club,
        })
    })
    .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuctionBody {
    managers: Option<u32>,
    budget: Option<f64>,
    budget_left: Option<f64>,
    style: Option<Style>,
    rules: Option<SquadRules>,
    #[serde(default)]
    owned: Vec<String>,
    #[serde(default)]
    unavailable: Vec<String>,
}

async fn auction(State(st): S, Path(l): Path<String>, Json(b): Json<AuctionBody>) -> R<BidPlan> {
    let l = league(&l)?;
    let pool = scored(&st, l).await?;
    let history: Vec<PastSale> = st
        .db
        .sales_of(l)
        .await?
        .iter()
        .map(|s| PastSale {
            cote: s.cote,
            price: s.price,
        })
        .collect();
    let owned_ids: HashSet<String> = b.owned.into_iter().collect();
    let res = tokio::task::spawn_blocking(move || {
        let owned: Vec<Scored> = pool
            .iter()
            .filter(|s| owned_ids.contains(&s.p.id))
            .cloned()
            .collect();
        let rules = b.rules.unwrap_or_default();
        let budget = b.budget.unwrap_or(500.0);
        let m = Market {
            managers: b.managers.unwrap_or(8),
            budget,
            rules: &rules,
            style: b.style.unwrap_or(Style::Equilibre),
            history: &history,
        };
        plan_bids(
            &pool,
            &m,
            b.budget_left.unwrap_or(budget),
            &owned,
            &b.unavailable,
        )
    })
    .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaleIn {
    player_id: String,
    price: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SalesBody {
    league_size: Option<u32>,
    sales: Vec<SaleIn>,
}

/// Prix réels d'un tour (les vôtres et ceux des adversaires) pour affiner les estimations.
async fn sales(State(st): S, Path(l): Path<String>, Json(b): Json<SalesBody>) -> R {
    let l = league(&l)?;
    let cotes: HashMap<String, f64> = st
        .db
        .players_of(l)
        .await?
        .into_iter()
        .map(|p| (p.id, p.cote))
        .collect();
    let docs: Vec<SaleDoc> = b
        .sales
        .into_iter()
        .filter(|s| s.price > 0.0)
        .filter_map(|s| {
            cotes.get(&s.player_id).map(|c| SaleDoc {
                league: l,
                cote: *c,
                price: s.price,
                player_id: s.player_id,
                league_size: b.league_size.unwrap_or(8),
            })
        })
        .collect();
    let n = docs.len();
    if n > 0 {
        st.db.sales.insert_many(docs).await?;
    }
    Ok(Json(json!({"saved": n})))
}

#[derive(Deserialize)]
struct LineupBody {
    squad: Vec<String>,
    formation: Option<String>,
}

async fn lineup(State(st): S, Path(l): Path<String>, Json(b): Json<LineupBody>) -> R<Lineup> {
    let ids: HashSet<String> = b.squad.into_iter().collect();
    let squad: Vec<Scored> = scored(&st, league(&l)?)
        .await?
        .into_iter()
        .filter(|s| ids.contains(&s.p.id))
        .collect();
    Ok(Json(
        match b.formation.as_deref().filter(|f| !f.is_empty()) {
            Some(f) => best_lineup(&squad, f, 7).ok_or_else(|| bad("formation inconnue"))?,
            None => best_formation(&squad),
        },
    ))
}

async fn standings(State(st): S, Path(l): Path<String>) -> R {
    Ok(Json(iso(&football::standings(&st.db, league(&l)?).await?)?))
}

async fn next_round(State(st): S, Path(l): Path<String>) -> R {
    Ok(Json(
        iso(&football::next_round(&st.db, league(&l)?).await?)?,
    ))
}

#[derive(Deserialize)]
struct NewsQ {
    club: Option<String>,
    player: Option<String>,
    tag: Option<String>,
}

async fn news_list(State(st): S, Path(l): Path<String>, Query(q): Query<NewsQ>) -> R {
    let e = |o: Option<String>| o.filter(|s| !s.is_empty());
    Ok(Json(iso(&news::list(
        &st.db,
        league(&l)?,
        e(q.club),
        e(q.player),
        e(q.tag),
    )
    .await?)?))
}

async fn unmapped(State(st): S, Path(l): Path<String>) -> R {
    let l = league(&l)?;
    let clubs: HashSet<String> = st
        .db
        .players_of(l)
        .await?
        .into_iter()
        .map(|p| p.club)
        .collect();
    let teams = football::standings(&st.db, l).await?;
    let mapped: HashSet<&String> = teams.iter().map(|t| &t.mpg_code).collect();
    let mut without: Vec<&String> = clubs.iter().filter(|c| !mapped.contains(c)).collect();
    without.sort();
    Ok(Json(json!({
        "clubsWithoutTeam": without,
        "teamsWithoutPlayers": teams.iter().filter(|t| !clubs.contains(&t.mpg_code)).map(|t| json!({"fdId": t.fd_id, "name": t.name, "tla": t.tla, "mpgCode": t.mpg_code})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodeBody {
    mpg_code: String,
}

async fn set_code(
    State(st): S,
    h: HeaderMap,
    Path((l, fd_id)): Path<(String, i64)>,
    Json(b): Json<CodeBody>,
) -> R {
    admin(&st, &h)?;
    let l = league(&l)?;
    st.db
        .teams
        .update_one(
            doc! {"league": l.code(), "fdId": fd_id},
            doc! {"$set": {"mpgCode": b.mpg_code.to_uppercase(), "mpgCodeLocked": true}},
        )
        .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportQ {
    dry_run: Option<bool>,
}

async fn import(
    State(st): S,
    h: HeaderMap,
    Path(l): Path<String>,
    Query(q): Query<ImportQ>,
    mut mp: Multipart,
) -> R {
    admin(&st, &h)?;
    let l = league(&l)?;
    let mut file = None;
    while let Some(field) = mp.next_field().await.map_err(|e| bad(e.to_string()))? {
        if field.name() == Some("file") {
            let name = field.file_name().unwrap_or("fichier").to_string();
            file = Some((name, field.bytes().await.map_err(|e| bad(e.to_string()))?));
        }
    }
    let (name, bytes) = file.ok_or_else(|| bad("Fichier manquant (champ \"file\")"))?;
    let rep = ingest::load(&bytes, &name, l).map_err(|e| bad(e.to_string()))?;
    if rep.players.is_empty() {
        return Err(bad(format!(
            "Aucun joueur reconnu. Colonnes : {:?}",
            rep.mapping
        )));
    }
    if q.dry_run.unwrap_or(false) {
        return Ok(Json(
            json!({"count": rep.players.len(), "mapping": rep.mapping, "skipped": rep.skipped, "preview": &rep.players[..rep.players.len().min(10)]}),
        ));
    }
    let skipped = rep.skipped.len();
    let mapping = rep.mapping;
    let (created, updated, cote_changes) = st
        .db
        .upsert_players(rep.players, &format!("import:{name}"))
        .await?;
    Ok(Json(
        json!({"created": created, "updated": updated, "coteChanges": cote_changes, "skipped": skipped, "mapping": mapping}),
    ))
}

async fn refresh(State(st): S, h: HeaderMap, Path(l): Path<String>) -> R {
    admin(&st, &h)?;
    let l = league(&l)?;
    let fb = football::refresh(&st.db, &st.fd, l)
        .await
        .map_err(|e| e.to_string());
    let nw = news::refresh(&st.db, l, &st.extra_feeds)
        .await
        .map_err(|e| e.to_string());
    Ok(Json(
        json!({"football": fb.unwrap_or_else(|e| json!({"error": e})), "news": nw.unwrap_or_else(|e| json!({"error": e}))}),
    ))
}

#[cfg(test)]
pub fn iso_for_test<T: serde::Serialize>(v: &T) -> Value {
    iso(v).ok().unwrap()
}
