//! Comptes e-mail + mot de passe et sessions par cookie, sans service externe.
//!
//! Mots de passe hachés en PBKDF2-HMAC-SHA256 (écrit ici avec `sha2`, sans autre dépendance).
//! Sessions : seul le hachage SHA-256 du jeton est stocké, Mongo purge les sessions expirées (index TTL).
//! Pas de mot de passe oublié : supprimer le compte dans la collection `users` (les équipes restent).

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

const SESSION_DAYS: i64 = 60;
const COOKIE: &str = "mpg_session";
const PBKDF2_ROUNDS: u32 = 100_000;
const MAX_FAILS: i32 = 5;

pub struct AuthConfig {
    /// adresses autorisées à créer un compte (vide = tout le monde)
    pub allowed: Vec<String>,
}

fn token() -> String {
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .expect("/dev/urandom");
    hex(&b)
}

fn hash(t: &str) -> String {
    hex(&Sha256::digest(t.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let pad = |x: u8| k.iter().map(|b| b ^ x).collect::<Vec<u8>>();
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(msg).finalize();
    Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize().into()
}

/// PBKDF2-HMAC-SHA256, un bloc de 32 octets (RFC 8018).
fn pbkdf2(pw: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut u = hmac(pw, &[salt, &1u32.to_be_bytes()].concat());
    let mut t = u;
    for _ in 1..rounds {
        u = hmac(pw, &u);
        t.iter_mut().zip(u).for_each(|(a, b)| *a ^= b);
    }
    t
}

/// `pbkdf2$<tours>$<sel>$<hachage>` en hexadécimal.
fn hash_password(pw: &str) -> String {
    let salt = &token()[..32];
    format!("pbkdf2${PBKDF2_ROUNDS}${salt}${}", hex(&pbkdf2(pw.as_bytes(), salt.as_bytes(), PBKDF2_ROUNDS)))
}

fn check_password(pw: &str, stored: &str) -> bool {
    let [_, rounds, salt, want] = stored.split('$').collect::<Vec<_>>()[..] else { return false };
    let Ok(rounds) = rounds.parse() else { return false };
    let got = hex(&pbkdf2(pw.as_bytes(), salt.as_bytes(), rounds));
    // comparaison en temps constant
    got.len() == want.len() && got.bytes().zip(want.bytes()).fold(0, |acc, (a, b)| acc | (a ^ b)) == 0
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
pub struct LoginBody {
    email: String,
    password: String,
}

fn valid_password(pw: &str) -> Result<(), ApiError> {
    if pw.chars().count() < 8 || pw.len() > 200 {
        return Err(err(StatusCode::BAD_REQUEST, "mot de passe de 8 caractères minimum"));
    }
    Ok(())
}

/// Vérifie le mot de passe d'un compte ; 5 échecs bloquent le compte 5 minutes.
async fn verify(st: &AppState, u: &Document, pw: &str) -> Result<(), ApiError> {
    let id = u.get_str("id")?;
    if u.get_datetime("locked_until").is_ok_and(|d| *d > bson::DateTime::now()) {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'essais, réessayez dans quelques minutes"));
    }
    if !check_password(pw, u.get_str("password").unwrap_or("")) {
        let fails = u.get_i32("fails").unwrap_or(0) + 1;
        let lock = if fails >= MAX_FAILS { doc! {"fails": 0, "locked_until": expires_in(Duration::minutes(5))} } else { doc! {"fails": fails} };
        st.db.users.update_one(doc! {"id": id}, doc! {"$set": lock}).await?;
        return Err(err(StatusCode::UNAUTHORIZED, "e-mail ou mot de passe incorrect"));
    }
    st.db.users.update_one(doc! {"id": id}, doc! {"$set": {"fails": 0}}).await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct PasswordBody {
    current: String,
    new: String,
}

/// Changement de mot de passe : les autres sessions du compte sont fermées.
pub async fn password(State(st): State<Arc<AppState>>, h: HeaderMap, Json(b): Json<PasswordBody>) -> Result<Json<serde_json::Value>, ApiError> {
    let id = user(&st, &h).await?;
    valid_password(&b.new)?;
    let u = st.db.users.find_one(doc! {"id": &id}).await?.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "compte supprimé"))?;
    verify(&st, &u, &b.current).await.map_err(|e| if e.0 == StatusCode::UNAUTHORIZED { err(StatusCode::FORBIDDEN, "mot de passe actuel incorrect") } else { e })?;
    st.db.users.update_one(doc! {"id": &id}, doc! {"$set": {"password": hash_password(&b.new)}}).await?;
    let mine = session_token(&h).map(|t| hash(&t)).unwrap_or_default();
    st.db.sessions.delete_many(doc! {"user": &id, "hash": {"$ne": mine}}).await?;
    Ok(Json(json!({"ok": true})))
}

/// Connexion, ou création du compte à la première connexion d'une adresse invitée.
pub async fn login(State(st): State<Arc<AppState>>, h: HeaderMap, Json(b): Json<LoginBody>) -> Result<Response, ApiError> {
    let email = b.email.trim().to_lowercase();
    if email.len() > 254 || !email.contains('@') || email.contains(char::is_whitespace) {
        return Err(err(StatusCode::BAD_REQUEST, "adresse e-mail invalide"));
    }
    valid_password(&b.password)?;
    let users = &st.db.users;
    let id = match users.find_one(doc! {"email": &email}).await? {
        Some(u) => {
            verify(&st, &u, &b.password).await?;
            u.get_str("id")?.to_string()
        }
        None => {
            if !st.auth.allowed.is_empty() && !st.auth.allowed.contains(&email) {
                return Err(err(StatusCode::FORBIDDEN, "cette adresse n'est pas invitée"));
            }
            let first = users.estimated_document_count().await? == 0;
            let id = token()[..16].to_string();
            users
                .insert_one(doc! {"id": &id, "email": &email, "password": hash_password(&b.password), "created": bson::DateTime::now()})
                .await?;
            if first {
                // premier compte : il récupère les effectifs d'avant la connexion
                st.db.squads.update_many(doc! {"owner": {"$exists": false}}, doc! {"$set": {"owner": &id}}).await?;
            }
            id
        }
    };
    let t = token();
    st.db
        .sessions
        .insert_one(doc! {"hash": hash(&t), "user": &id, "expires": expires_in(Duration::days(SESSION_DAYS))})
        .await?;
    // Secure seulement derrière un proxy HTTPS : en HTTP simple, le navigateur refuserait le cookie
    let https = h.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let secure = if https { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={t}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}{secure}", SESSION_DAYS * 86400);
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"email": email}))).into_response())
}

pub async fn me(State(st): State<Arc<AppState>>, h: HeaderMap) -> Result<Json<serde_json::Value>, ApiError> {
    let id = user(&st, &h).await?;
    let u = st.db.users.find_one(doc! {"id": &id}).await?.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "compte supprimé"))?;
    // expiration du jeton MPG gardé (secondes Unix), si encore valable
    let mpg = u.get_i64("mpgTokenExp").ok().filter(|e| *e > chrono::Utc::now().timestamp());
    Ok(Json(json!({"email": u.get_str("email")?, "mpgTokenExp": mpg, "mpgRefresh": u.get_str("mpgRefresh").is_ok()})))
}

pub async fn logout(State(st): State<Arc<AppState>>, h: HeaderMap) -> Result<Response, ApiError> {
    if let Some(t) = session_token(&h) {
        st.db.sessions.delete_one(doc! {"hash": hash(&t)}).await?;
    }
    let cookie = format!("{COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0");
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"ok": true}))).into_response())
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn pbkdf2_vecteurs_rfc() {
        // vecteurs PBKDF2-HMAC-SHA256 connus (P = "password", S = "salt")
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 1)), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 2)), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
    }

    #[test]
    fn mot_de_passe() {
        let h = format!("pbkdf2$3$sel${}", hex(&pbkdf2(b"secret123", b"sel", 3)));
        assert!(check_password("secret123", &h));
        assert!(!check_password("secret124", &h));
        assert!(!check_password("secret123", "n'importe quoi"));
    }
}
