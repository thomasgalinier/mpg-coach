//! Connexion par lien magique (sans mot de passe) et sessions par cookie.
//!
//! Le lien envoyé pointe vers le front (`/?login=…`), qui le valide par un POST :
//! les antivirus de messagerie qui ouvrent les liens ne consomment donc pas le jeton.
//! Seuls les hachages SHA-256 des jetons sont stockés. Mongo purge les jetons expirés (index TTL).

use crate::routes::{ApiError, AppState};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::Json;
use bson::{Document, doc};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::Arc;

const LOGIN_MINUTES: i64 = 15;
const SESSION_DAYS: i64 = 60;
const COOKIE: &str = "mpg_session";

pub struct AuthConfig {
    /// URL publique du front, pour le lien de l'e-mail (ex. https://mpg.exemple.fr)
    pub public_url: String,
    /// adresses autorisées (vide = tout le monde)
    pub allowed: Vec<String>,
    /// clé API Brevo ; vide = le lien est écrit dans les logs (dev)
    pub brevo_key: String,
    pub mail_from: String,
}

fn token() -> String {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .expect("/dev/urandom");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash(t: &str) -> String {
    Sha256::digest(t.as_bytes()).iter().map(|x| format!("{x:02x}")).collect()
}

fn expires_in(d: Duration) -> bson::DateTime {
    bson::DateTime::from_chrono(Utc::now() + d)
}

fn err(code: StatusCode, m: &str) -> ApiError {
    ApiError(code, m.into())
}

fn session_token(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(&format!("{COOKIE}=")).map(str::to_string))
}

/// Id de l'utilisateur connecté, d'après le cookie de session.
pub async fn user(st: &AppState, h: &HeaderMap) -> Result<String, ApiError> {
    let t = session_token(h).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "non connecté"))?;
    let s = st
        .db
        .sessions
        .find_one(doc! {"hash": hash(&t), "expires": {"$gt": bson::DateTime::now()}})
        .await?
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "session expirée"))?;
    Ok(s.get_str("user")?.to_string())
}

#[derive(Deserialize)]
pub struct RequestBody {
    email: String,
}

pub async fn request(State(st): State<Arc<AppState>>, Json(b): Json<RequestBody>) -> Result<Json<serde_json::Value>, ApiError> {
    let email = b.email.trim().to_lowercase();
    if email.len() > 254 || !email.contains('@') || email.contains(char::is_whitespace) {
        return Err(err(StatusCode::BAD_REQUEST, "adresse e-mail invalide"));
    }
    let a = &st.auth;
    if !a.allowed.is_empty() && !a.allowed.contains(&email) {
        return Err(err(StatusCode::FORBIDDEN, "cette adresse n'est pas invitée"));
    }
    // un lien par minute et par adresse
    let recent = expires_in(Duration::minutes(LOGIN_MINUTES - 1));
    if st.db.logins.find_one(doc! {"email": &email, "expires": {"$gt": recent}}).await?.is_some() {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "un lien vient d'être envoyé, attendez une minute"));
    }
    let t = token();
    st.db
        .logins
        .insert_one(doc! {"hash": hash(&t), "email": &email, "expires": expires_in(Duration::minutes(LOGIN_MINUTES))})
        .await?;
    let link = format!("{}/?login={t}", a.public_url.trim_end_matches('/'));
    if a.brevo_key.is_empty() {
        tracing::warn!("BREVO_API_KEY absente, lien de connexion pour {email} : {link}");
    } else {
        let r = reqwest::Client::new()
            .post("https://api.brevo.com/v3/smtp/email")
            .header("api-key", &a.brevo_key)
            .json(&json!({
                "sender": {"name": "MPG coach", "email": a.mail_from},
                "to": [{"email": email}],
                "subject": "Connexion à MPG coach",
                "htmlContent": format!("<p>Pour vous connecter à MPG coach, ouvrez ce lien (valable {LOGIN_MINUTES} minutes) :</p><p><a href=\"{link}\">Se connecter</a></p><p>Vous n'avez rien demandé ? Ignorez cet e-mail.</p>"),
            }))
            .send()
            .await?;
        if !r.status().is_success() {
            let body = r.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("envoi Brevo refusé : {body}").into());
        }
    }
    Ok(Json(json!({"sent": true})))
}

#[derive(Deserialize)]
pub struct VerifyBody {
    token: String,
}

pub async fn verify(State(st): State<Arc<AppState>>, Json(b): Json<VerifyBody>) -> Result<Response, ApiError> {
    // usage unique : le jeton est supprimé en le lisant
    let login = st
        .db
        .logins
        .find_one_and_delete(doc! {"hash": hash(&b.token), "expires": {"$gt": bson::DateTime::now()}})
        .await?
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "lien invalide ou expiré, demandez-en un nouveau"))?;
    let email = login.get_str("email")?.to_string();
    let first = st.db.users.estimated_document_count().await? == 0;
    let user: Document = match st.db.users.find_one(doc! {"email": &email}).await? {
        Some(u) => u,
        None => {
            let u = doc! {"id": &token()[..16], "email": &email, "created": bson::DateTime::now()};
            st.db.users.insert_one(&u).await?;
            u
        }
    };
    let id = user.get_str("id")?.to_string();
    if first {
        // premier compte : il récupère les effectifs d'avant la connexion
        st.db.squads.update_many(doc! {"owner": {"$exists": false}}, doc! {"$set": {"owner": &id}}).await?;
    }
    let t = token();
    st.db
        .sessions
        .insert_one(doc! {"hash": hash(&t), "user": &id, "expires": expires_in(Duration::days(SESSION_DAYS))})
        .await?;
    let secure = if st.auth.public_url.starts_with("https") { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={t}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{secure}", SESSION_DAYS * 86400);
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"email": email}))).into_response())
}

pub async fn me(State(st): State<Arc<AppState>>, h: HeaderMap) -> Result<Json<serde_json::Value>, ApiError> {
    let id = user(&st, &h).await?;
    let u = st.db.users.find_one(doc! {"id": &id}).await?.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "compte supprimé"))?;
    Ok(Json(json!({"email": u.get_str("email")?})))
}

pub async fn logout(State(st): State<Arc<AppState>>, h: HeaderMap) -> Result<Response, ApiError> {
    if let Some(t) = session_token(&h) {
        st.db.sessions.delete_one(doc! {"hash": hash(&t)}).await?;
    }
    let cookie = format!("{COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0");
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"ok": true}))).into_response())
}
