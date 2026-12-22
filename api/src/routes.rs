//! Routes HTTP (axum). Écritures protégées par l'en-tête x-admin-key si ADMIN_KEY est défini.

use crate::db::{Db, DraftDoc, SaleDoc, SquadDoc};
use crate::domain::*;
use crate::optimizer::*;
use crate::scoring::{DEFAULT_WEIGHTS, score};
use crate::{auth, ingest, mpg, mpgstats, news};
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
    pub admin_key: String,
    pub extra_feeds: Vec<String>,
    pub auth: crate::auth::AuthConfig,
}
type S = State<Arc<AppState>>;

pub struct ApiError(pub StatusCode, pub String);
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
    League::parse(s).ok_or_else(|| bad(format!("Championnat inconnu : {s} (L1, PL, LIGA, L2, SA, LDC, LS)")))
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

async fn squads_list(State(st): S, h: HeaderMap) -> R {
    let me = auth::user(&st, &h).await?;
    let v: Vec<SquadDoc> = st.db.squads.find(doc! {"owner": me}).await?.try_collect().await?;
    Ok(Json(json!(v)))
}

#[derive(Deserialize)]
struct SquadBody {
    league: League,
    name: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    bonuses: HashMap<String, u32>,
    #[serde(default)]
    tournament: bool,
}

async fn squad_put(State(st): S, h: HeaderMap, Path(id): Path<String>, Json(b): Json<SquadBody>) -> R {
    let me = auth::user(&st, &h).await?;
    check_squad(&id, b.name.trim(), &b.ids)?;
    if b.bonuses.len() > 20 || b.bonuses.iter().any(|(k, v)| k.len() > 40 || *v > 99) {
        return Err(bad("stock d'atouts invalide"));
    }
    if st.db.squads.find_one(doc! {"id": &id, "owner": {"$ne": &me}}).await?.is_some() {
        return Err(ApiError(StatusCode::FORBIDDEN, "équipe d'un autre compte".into()));
    }
    // les équipes viennent de la synchro MPG : seuls les atouts et le mode se modifient ici
    let Some(mut d) = st.db.squads.find_one(doc! {"id": &id, "owner": &me}).await? else {
        return Err(ApiError(StatusCode::NOT_FOUND, "équipe inconnue : elle vient de la synchro MPG".into()));
    };
    d.bonuses = b.bonuses;
    d.tournament = b.tournament;
    st.db.squads.replace_one(doc! {"id": &id, "owner": &me}, &d).await?;
    Ok(Json(json!(d)))
}

async fn squad_delete(State(st): S, h: HeaderMap, Path(id): Path<String>) -> R {
    let me = auth::user(&st, &h).await?;
    st.db.squads.delete_one(doc! {"id": id, "owner": me}).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct MpgSyncBody {
    #[serde(default)]
    token: String,
}

fn token_ok(t: &str) -> bool {
    t.len() <= 8192 && t.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Jeton MPG utilisable : celui gardé s'il est valide, sinon renouvelé avec le refresh token gardé
/// (`force` : le jeton gardé vient d'être refusé par MPG).
pub async fn mpg_access(db: &Db, me: &str, force: bool) -> Result<String, ApiError> {
    let u = db.users.find_one(doc! {"id": me}).await?.ok_or_else(|| bad("compte supprimé"))?;
    if let (Ok(t), Ok(exp), false) = (u.get_str("mpgToken"), u.get_i64("mpgTokenExp"), force) {
        if exp > chrono::Utc::now().timestamp() {
            return Ok(t.to_string());
        }
    }
    let (Ok(iss), Ok(client), Ok(rt)) = (u.get_str("mpgIss"), u.get_str("mpgClient"), u.get_str("mpgRefresh")) else {
        return Err(bad("jeton MPG absent ou expiré : renvoyez-le depuis mpg.football (favori)"));
    };
    match mpg::refresh(iss, client, rt).await {
        Ok((access, exp, next)) => {
            db.users.update_one(doc! {"id": me}, doc! {"$set": {"mpgToken": &access, "mpgTokenExp": exp, "mpgRefresh": next}}).await?;
            Ok(access)
        }
        Err(e) => {
            if e.to_string().starts_with("connexion MPG expirée") {
                db.users.update_one(doc! {"id": me}, doc! {"$unset": {"mpgToken": "", "mpgTokenExp": "", "mpgRefresh": "", "mpgClient": "", "mpgIss": ""}}).await?;
            }
            Err(bad(e.to_string()))
        }
    }
}

/// Importe les équipes du compte MPG. Un jeton envoyé (`jeton~refresh~client`, les deux derniers facultatifs)
/// est gardé sur le compte ; avec le refresh token, le serveur renouvelle seul le jeton. Sans jeton, on reprend celui gardé.
async fn mpg_sync(State(st): S, h: HeaderMap, Json(b): Json<MpgSyncBody>) -> R {
    let me = auth::user(&st, &h).await?;
    let users = &st.db.users;
    let mut parts = b.token.trim().split('~');
    let (t, rt, client) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let mut sent_refresh = None;
    let mut token = if t.is_empty() {
        mpg_access(&st.db, &me, false).await?
    } else {
        let exp = token_ok(t).then(|| mpg::token_exp(t)).flatten().ok_or_else(|| bad("jeton MPG invalide"))?;
        users.update_one(doc! {"id": &me}, doc! {"$set": {"mpgToken": t, "mpgTokenExp": exp}}).await?;
        if !rt.is_empty() && token_ok(rt) && !client.is_empty() && token_ok(client) {
            sent_refresh = mpg::token_iss(t).map(|iss| (iss, client.to_string(), rt.to_string()));
        }
        t.to_string()
    };
    let mut res = mpg::sync(&st.db, &me, &token).await;
    // jeton gardé refusé par MPG (révoqué) : un renouvellement, puis un second essai
    if t.is_empty() && res.as_ref().is_err_and(|e| e.to_string().starts_with("jeton MPG refusé")) {
        if let Ok(nt) = mpg_access(&st.db, &me, true).await {
            token = nt;
            res = mpg::sync(&st.db, &me, &token).await;
        }
    }
    match res {
        Ok(v) => {
            // MPG a accepté le jeton : son émetteur est donc bien celui de MPG, on peut garder le refresh token
            if let Some((iss, client, rt)) = sent_refresh {
                users.update_one(doc! {"id": &me}, doc! {"$set": {"mpgIss": iss, "mpgClient": client, "mpgRefresh": rt}}).await?;
            }
            Ok(Json(v))
        }
        Err(e) => {
            if e.to_string().starts_with("jeton MPG refusé") {
                users.update_one(doc! {"id": &me}, doc! {"$unset": {"mpgToken": "", "mpgTokenExp": ""}}).await?;
            }
            Err(bad(e.to_string()))
        }
    }
}

async fn drafts_list(State(st): S, h: HeaderMap) -> R {
    let me = auth::user(&st, &h).await?;
    let v: Vec<DraftDoc> = st.db.drafts.find(doc! {"owner": me}).await?.try_collect().await?;
    Ok(Json(json!(v)))
}

async fn draft_put(State(st): S, h: HeaderMap, Path(id): Path<String>, Json(mut d): Json<DraftDoc>) -> R {
    let me = auth::user(&st, &h).await?;
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(bad("identifiant de draft invalide"));
    }
    if d.name.trim().is_empty() || d.name.chars().count() > 60 {
        return Err(bad("le nom doit faire 1 à 60 caractères"));
    }
    if d.owned.len() > 100 || d.taken.len() > 600 || d.rules.to_string().len() > 4000 || d.style.len() > 20 {
        return Err(bad("draft trop grande"));
    }
    d.id = id.clone();
    d.owner = Some(me.clone());
    st.db.drafts.replace_one(doc! {"id": &id, "owner": &me}, &d).upsert(true).await?;
    Ok(Json(json!(d)))
}

async fn draft_delete(State(st): S, h: HeaderMap, Path(id): Path<String>) -> R {
    let me = auth::user(&st, &h).await?;
    st.db.drafts.delete_one(doc! {"id": id, "owner": me}).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct MatchQ {
    squad: String,
}

/// Mon match de tournoi en cours : ma compo validée sur MPG et celle de l'adversaire (ids de nos joueurs).
async fn mpg_match(State(st): S, h: HeaderMap, Query(q): Query<MatchQ>) -> R {
    let me = auth::user(&st, &h).await?;
    let squad = st.db.squads.find_one(doc! {"id": &q.squad, "owner": &me}).await?.ok_or_else(|| bad("équipe introuvable"))?;
    let short = squad.id.strip_prefix("mpg-").filter(|_| squad.tournament).ok_or_else(|| bad("pas une équipe de tournoi synchronisée avec MPG"))?;
    let token = mpg_access(&st.db, &me, false).await?;
    let (mine, opp) = mpg::coach(&token, &format!("mpg_tournament_{short}")).await.map_err(|e| bad(e.to_string()))?;
    let all: Vec<i64> = mine.xi.iter().chain(&mine.bench).chain(&opp.xi).chain(&opp.bench).copied().collect();
    let ours: HashMap<i64, String> = st
        .db
        .players
        .find(doc! {"league": squad.league.code(), "mpgId": {"$in": &all}})
        .await?
        .try_collect::<Vec<_>>()
        .await?
        .into_iter()
        .filter_map(|d| Some((d.stats.mpg_id?, d.stats.id)))
        .collect();
    let map = |s: &mpg::Side| {
        let ids = |v: &[i64]| v.iter().filter_map(|k| ours.get(k).cloned()).collect::<Vec<_>>();
        json!({"name": s.name, "formation": s.formation, "score": s.score, "xi": ids(&s.xi), "bench": ids(&s.bench),
               "captain": s.captain.and_then(|k| ours.get(&k)), "unknown": s.xi.len() + s.bench.len() - ids(&s.xi).len() - ids(&s.bench).len()})
    };
    Ok(Json(json!({"mine": map(&mine), "opponent": map(&opp)})))
}

async fn mpg_token_delete(State(st): S, h: HeaderMap) -> R {
    let me = auth::user(&st, &h).await?;
    st.db.users.update_one(doc! {"id": &me}, doc! {"$unset": {"mpgToken": "", "mpgTokenExp": "", "mpgRefresh": "", "mpgClient": "", "mpgIss": ""}}).await?;
    Ok(Json(json!({"ok": true})))
}

async fn push_key() -> R {
    let kp = crate::push::vapid().ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "alertes non configurées".into()))?;
    Ok(Json(json!({"key": crate::push::public_key(&kp)})))
}

#[derive(Deserialize)]
struct PushSub {
    endpoint: String,
    p256dh: String,
    auth: String,
}

async fn push_subscribe(State(st): S, h: HeaderMap, Json(b): Json<PushSub>) -> R {
    let me = auth::user(&st, &h).await?;
    if !b.endpoint.starts_with("https://") || b.endpoint.len() > 1000 || b.p256dh.len() > 200 || b.auth.len() > 100 {
        return Err(bad("abonnement invalide"));
    }
    // un abonnement par endpoint ; on repart d'un état vierge pour ne pas alerter sur l'existant
    st.db.users.update_one(doc! {"id": &me}, doc! {"$pull": {"push": {"endpoint": &b.endpoint}}}).await?;
    st.db.users.update_one(doc! {"id": &me}, doc! {"$push": {"push": {"endpoint": b.endpoint, "p256dh": b.p256dh, "auth": b.auth}}}).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct PushOff {
    endpoint: String,
}

async fn push_unsubscribe(State(st): S, h: HeaderMap, Json(b): Json<PushOff>) -> R {
    let me = auth::user(&st, &h).await?;
    st.db.users.update_one(doc! {"id": &me}, doc! {"$pull": {"push": {"endpoint": b.endpoint}}}).await?;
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
    let fx = mpgstats::fixture_contexts(&st.db, l)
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
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/password", post(auth::password))
        .route("/api/mpg/sync", post(mpg_sync))
        .route("/api/mpg/match", get(mpg_match))
        .route("/api/drafts", get(drafts_list))
        .route("/api/drafts/{id}", put(draft_put).delete(draft_delete))
        .route("/api/push", get(push_key).post(push_subscribe).delete(push_unsubscribe))
        .route("/api/mpg/token", axum::routing::delete(mpg_token_delete))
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
    // Tournoi (REGLES §10) : 250 M€, 18 joueurs maximum, 3 par club
    let rules = b.rules.unwrap_or(SquadRules {
        size_max: 18,
        ..Default::default()
    });
    // le calcul est CPU : on le sort du runtime async
    let res = tokio::task::spawn_blocking(move || {
        optimize_squad(SquadInput {
            pool: &pool,
            budget: b.budget.unwrap_or(250.0),
            rules: &rules,
            price: &|s| s.p.cote,
            locked: &b.locked,
            excluded: &b.excluded,
            max_per_club: b.max_per_club,
            // remplaçants comptés à 15 % (2e gardien 5 %) : +2 à +9 % de qualification, pas significatif (SIMULATIONS §2.12)
            bench_weight: [0.05, 0.15],
            cost_bonus: 0.0005,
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
    /// achats des autres managers (synchro MPG) : leur budget restant et leurs besoins font les prix des tours suivants
    #[serde(default)]
    taken: Vec<TakenIn>,
    /// draft en cours : ses prix réels affinent l'estimation (sans draft, pas d'historique)
    draft: Option<String>,
}

#[derive(Deserialize)]
struct TakenIn {
    id: String,
    price: Option<f64>,
    by: Option<String>,
}

async fn auction(State(st): S, Path(l): Path<String>, Json(b): Json<AuctionBody>) -> R<BidPlan> {
    let l = league(&l)?;
    let pool = scored(&st, l).await?;
    let history: Vec<PastSale> = match &b.draft {
        Some(d) => st.db.sales_of(l, d).await?,
        None => vec![],
    }
        .iter()
        .map(|s| PastSale {
            cote: s.cote,
            price: s.price,
        })
        .collect();
    let owned_ids: HashSet<String> = b.owned.into_iter().collect();
    let (style, budget_left) = (b.style.unwrap_or(Style::Equilibre), b.budget_left.or(b.budget));
    let res = tokio::task::spawn_blocking(move || {
        let owned: Vec<Scored> = pool
            .iter()
            .filter(|s| owned_ids.contains(&s.p.id))
            .cloned()
            .collect();
        let rules = b.rules.unwrap_or_default();
        let budget = b.budget.unwrap_or(500.0);
        let taken: Vec<_> = b.taken.into_iter().filter_map(|t| Some((t.id, t.price, t.by?))).collect();
        let rivals = rivals_from(&pool, &taken, budget, &rules);
        let m = Market {
            managers: b.managers.unwrap_or(8),
            budget,
            rules: &rules,
            style: b.style.unwrap_or(Style::Equilibre),
            history: &history,
            rivals: &rivals,
            knapsack: PLAN_KNAPSACK,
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
    st.db.record("plan", l, doc! {
        "style": format!("{style:?}"),
        "budgetLeft": budget_left,
        "bids": res.bids.iter().map(|x| doc! {"id": &x.player.p.id, "cote": x.player.p.cote, "market": x.market_price, "bid": x.bid}).collect::<Vec<_>>(),
    }).await;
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
    draft: Option<String>,
    sales: Vec<SaleIn>,
}

/// Prix réels d'un tour payés par les adversaires, pour affiner les estimations de cette draft.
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
                src: b.draft.clone(),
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
    /// équipe de tournoi : égalités à l'attaque, départage à la moyenne, pas d'atouts (REGLES §10)
    #[serde(default)]
    tournament: bool,
    /// onze de l'adversaire (ids), s'il est connu : le dispositif est choisi contre lui
    #[serde(default)]
    opponent: Vec<String>,
}

async fn lineup(State(st): S, Path(l): Path<String>, Json(b): Json<LineupBody>) -> R<Lineup> {
    let ids: HashSet<String> = b.squad.into_iter().collect();
    let all = scored(&st, league(&l)?).await?;
    let opp: Vec<Scored> = all.iter().filter(|s| b.opponent.contains(&s.p.id)).cloned().collect();
    let squad: Vec<Scored> = all.into_iter().filter(|s| ids.contains(&s.p.id)).collect();
    let mode = if b.tournament { crate::sim::Mode::Tournoi } else { crate::sim::Mode::Ligue };
    let mut l = match b.formation.as_deref().filter(|f| !f.is_empty()) {
        Some(f) => best_lineup(&squad, f, 7).ok_or_else(|| bad("formation inconnue"))?,
        None => best_formation_vs(&squad, 1000, mode, &opp),
    };
    if b.tournament {
        l.bonuses.clear();
    } else {
        rank_bonuses(&mut l, &squad, 1000, &opp);
    }
    Ok(Json(l))
}

async fn standings(State(st): S, Path(l): Path<String>) -> R {
    Ok(Json(iso(&mpgstats::standings(&st.db, league(&l)?).await?)?))
}

async fn next_round(State(st): S, Path(l): Path<String>) -> R {
    Ok(Json(
        iso(&mpgstats::next_round(&st.db, league(&l)?).await?)?,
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
    let fb = mpgstats::refresh(&st.db, l).await.map_err(|e| e.to_string());
    let nw = news::refresh(&st.db, l, &st.extra_feeds)
        .await
        .map_err(|e| e.to_string());
    Ok(Json(
        json!({"mpgstats": fb.unwrap_or_else(|e| json!({"error": e})), "news": nw.unwrap_or_else(|e| json!({"error": e}))}),
    ))
}

#[cfg(test)]
pub fn iso_for_test<T: serde::Serialize>(v: &T) -> Value {
    iso(v).ok().unwrap()
}
