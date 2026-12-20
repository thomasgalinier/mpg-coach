//! Alertes Web Push : un joueur régulier d'une de tes équipes devient indisponible.
//! Clé VAPID dans `VAPID_PRIVATE` (base64url, générée par `mpg-coach vapid`). Sans elle, pas d'alertes.
use crate::db::{Db, PlayerDoc};
use crate::scoring::availability;
use anyhow::Result;
use base64ct::{Base64UrlUnpadded as B64, Encoding};
use bson::{Document, doc};
use futures::TryStreamExt;
use web_push_native::{Auth, WebPushBuilder, jwt_simple::algorithms::{ECDSAP256KeyPairLike, ES256KeyPair}, p256::PublicKey};

pub fn vapid() -> Option<ES256KeyPair> {
    let k = std::env::var("VAPID_PRIVATE").ok()?;
    ES256KeyPair::from_bytes(&B64::decode_vec(k.trim()).ok()?).ok()
}

/// Clé publique (point non compressé) que le navigateur donne à `pushManager.subscribe`.
pub fn public_key(kp: &ES256KeyPair) -> String {
    B64::encode_string(&kp.key_pair().public_key().to_bytes_uncompressed())
}

pub fn new_private_key() -> String {
    B64::encode_string(&ES256KeyPair::generate().to_bytes())
}

async fn send(kp: &ES256KeyPair, sub: &Document, body: &str) -> Result<reqwest::StatusCode> {
    let key = PublicKey::from_sec1_bytes(&B64::decode_vec(sub.get_str("p256dh")?)?)?;
    let auth = Auth::try_from(&*B64::decode_vec(sub.get_str("auth")?)?)?;
    let req = WebPushBuilder::new(sub.get_str("endpoint")?.parse()?, key, auth)
        .with_vapid(kp, "mailto:mpg-coach@homecyclehome.com")
        .build(body)?;
    let (p, b) = req.into_parts();
    let r = reqwest::Client::new().post(p.uri.to_string()).headers(p.headers).body(b).send().await?;
    Ok(r.status())
}

/// À lancer après chaque rafraîchissement des données : prévient des joueurs devenus indisponibles
/// depuis la dernière fois. La première passe d'un compte ne fait que mémoriser l'état (`alerted`).
pub async fn notify(db: &Db) -> Result<()> {
    let Some(kp) = vapid() else { return Ok(()) };
    let mut users = db.users.find(doc! {"push.0": {"$exists": true}}).await?;
    while let Some(u) = users.try_next().await? {
        let me = u.get_str("id")?.to_string();
        let ids: Vec<String> = db.squads.find(doc! {"owner": &me}).await?.try_collect::<Vec<_>>().await?.into_iter().flat_map(|s| s.ids).collect();
        let players: Vec<PlayerDoc> = db.players.find(doc! {"id": {"$in": &ids}}).await?.try_collect().await?;
        // « régulier » : joue au moins un match sur deux, sinon son absence ne change rien à la compo
        let out: Vec<&PlayerDoc> = players.iter().filter(|p| !availability(&p.stats).0 && p.stats.play_rate.max(p.stats.titu_rate) >= 0.5).collect();
        let mut now: Vec<String> = out.iter().map(|p| p.stats.id.clone()).collect();
        now.sort();
        let mut before: Option<Vec<String>> = u.get_array("alerted").ok().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect());
        if let Some(b) = before.as_mut() { b.sort(); }
        if before.as_ref() == Some(&now) {
            continue;
        }
        if let Some(b) = &before {
            let names: Vec<&str> = out.iter().filter(|p| !b.contains(&p.stats.id)).map(|p| p.stats.name.as_str()).collect();
            if !names.is_empty() {
                let msg = serde_json::json!({"title": "Joueur indisponible", "body": format!("{} : indisponible{}", names.join(", "), if names.len() > 1 { "s" } else { "" })}).to_string();
                let mut dead = vec![];
                for s in u.get_array("push")?.iter().filter_map(|s| s.as_document()) {
                    match send(&kp, s, &msg).await {
                        Ok(c) if c == 404 || c == 410 => dead.push(s.get_str("endpoint")?.to_string()),
                        Ok(_) => {}
                        Err(e) => tracing::warn!("push : {e:#}"),
                    }
                }
                if !dead.is_empty() {
                    db.users.update_one(doc! {"id": &me}, doc! {"$pull": {"push": {"endpoint": {"$in": dead}}}}).await?;
                }
            }
        }
        db.users.update_one(doc! {"id": &me}, doc! {"$set": {"alerted": now}}).await?;
    }
    Ok(())
}
