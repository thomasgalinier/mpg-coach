//! MPG coach : API Rust (axum + MongoDB).
//!
//! `mpg-coach serve`                       lance l'API (défaut)
//! `mpg-coach seed <L1|PL|LIGA|L2|SA|LDC|LS> <fichier>` importe un fichier de joueurs

mod auth;
mod db;
mod domain;
mod ingest;
mod mpg;
mod mpgstats;
mod news;
mod optimizer;
mod push;
mod routes;
mod scoring;
mod sim;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail};
use domain::League;
use routes::AppState;
use std::sync::Arc;
use tokio_cron_scheduler::{Job, JobScheduler};
use tower_http::{cors::CorsLayer, limit::RequestBodyLimitLayer, trace::TraceLayer};

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(env("RUST_LOG", "info,tower_http=info"))
        .init();
    if std::env::args().nth(1).as_deref() == Some("vapid") {
        println!("VAPID_PRIVATE={}", push::new_private_key());
        return Ok(());
    }
    let db = db::Db::connect(&env("MONGO_URL", "mongodb://localhost:27017/mpg"))
        .await
        .context("connexion MongoDB")?;
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.first().map(String::as_str) == Some("seed") {
        let (Some(l), Some(path)) = (args.get(1).and_then(|s| League::parse(s)), args.get(2))
        else {
            bail!("usage : mpg-coach seed <L1|PL|LIGA|L2|SA|LDC|LS> <fichier>");
        };
        let rep = ingest::load(&std::fs::read(path)?, path, l)?;
        println!(
            "colonnes : {:?}\nlignes ignorées : {}",
            rep.mapping,
            rep.skipped.len()
        );
        let (c, u, ch) = db
            .upsert_players(rep.players, &format!("seed:{path}"))
            .await?;
        println!("créés {c}, mis à jour {u}, cotes modifiées {ch}");
        return Ok(());
    }

    let state = Arc::new(AppState {
        db,
        admin_key: env("ADMIN_KEY", ""),
        extra_feeds: env("NEWS_FEEDS", "")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
        auth: auth::AuthConfig {
            allowed: env("ALLOWED_EMAILS", "")
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        },
    });
    schedule(state.clone()).await?;

    let app = routes::router(state)
        .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());
    let addr = format!("0.0.0.0:{}", env("PORT", "3000"));
    tracing::info!("API MPG coach sur {addr}");
    axum::serve(tokio::net::TcpListener::bind(&addr).await?, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

/// MPG Stats pour tous les championnats, l'un après l'autre.
async fn refresh_mpg(st: &AppState) {
    for l in League::ALL {
        if let Err(e) = mpgstats::refresh(&st.db, l).await {
            tracing::error!("MPG Stats {} : {e:#}", l.code());
        }
    }
    if let Err(e) = push::notify(&st.db).await {
        tracing::error!("alertes push : {e:#}");
    }
}

/// Synchro MPG automatique après chaque tour de mercato (3 h de rattrapage au plus) : enregistre les
/// prix réels dans `mercato_log` sans attendre l'ouverture de l'app.
async fn mercato_sync(st: &AppState) {
    use futures::TryStreamExt;
    let now = chrono::Utc::now();
    let Ok(cur) = st.db.drafts.find(mongodb::bson::doc! {"mpg": true, "nextTurn": {"$exists": true}}).await else { return };
    let drafts: Vec<db::DraftDoc> = cur.try_collect().await.unwrap_or_default();
    let mut owners: Vec<String> = drafts
        .iter()
        .filter(|d| {
            d.next_turn.as_deref().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).is_some_and(|t| {
                let late = now.signed_duration_since(t);
                late > chrono::Duration::minutes(2) && late < chrono::Duration::hours(3)
            })
        })
        .filter_map(|d| d.owner.clone())
        .collect();
    owners.sort();
    owners.dedup();
    for o in owners {
        let r = match routes::mpg_access(&st.db, &o, false).await {
            Ok(t) => mpg::sync(&st.db, &o, &t).await.map(|_| ()),
            Err(_) => Err(anyhow::anyhow!("jeton MPG indisponible")),
        };
        if let Err(e) = r {
            tracing::error!("synchro mercato : {e:#}");
        }
    }
}

/// Tâches planifiées (cron à 6 champs, secondes en tête, heure UTC). Les données
/// MPG Stats sont aussi chargées au démarrage.
async fn schedule(st: Arc<AppState>) -> Result<()> {
    let s = st.clone();
    tokio::spawn(async move { refresh_mpg(&s).await });
    let sched = JobScheduler::new().await?;
    let s = st.clone();
    sched
        .add(Job::new_async(
            env("CRON_MPG", "0 0 */2 * * *").as_str(),
            move |_, _| {
                let s = s.clone();
                Box::pin(async move { refresh_mpg(&s).await })
            },
        )?)
        .await?;
    let s = st.clone();
    sched
        .add(Job::new_async(
            env("CRON_NEWS", "0 15 */2 * * *").as_str(),
            move |_, _| {
                let s = s.clone();
                Box::pin(async move {
                    for l in League::ALL {
                        if let Err(e) = news::refresh(&s.db, l, &s.extra_feeds).await {
                            tracing::error!("actus {} : {e:#}", l.code());
                        }
                    }
                })
            },
        )?)
        .await?;
    let s = st.clone();
    sched
        .add(Job::new_async("0 */5 * * * *", move |_, _| {
            let s = s.clone();
            Box::pin(async move { mercato_sync(&s).await })
        })?)
        .await?;
    sched.start().await?;
    Ok(())
}
