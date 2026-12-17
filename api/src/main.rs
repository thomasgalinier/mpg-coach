//! MPG coach : API Rust (axum + MongoDB).
//!
//! `mpg-coach serve`                       lance l'API (défaut)
//! `mpg-coach seed <L1|PL|LIGA> <fichier>` importe un fichier de joueurs

mod db;
mod domain;
mod football;
mod ingest;
mod news;
mod optimizer;
mod routes;
mod scoring;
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
    let db = db::Db::connect(&env("MONGO_URL", "mongodb://localhost:27017/mpg"))
        .await
        .context("connexion MongoDB")?;
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.first().map(String::as_str) == Some("seed") {
        let (Some(l), Some(path)) = (args.get(1).and_then(|s| League::parse(s)), args.get(2))
        else {
            bail!("usage : mpg-coach seed <L1|PL|LIGA> <fichier>");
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
        fd: football::FootballData::new(env("FOOTBALL_DATA_TOKEN", "")),
        admin_key: env("ADMIN_KEY", ""),
        extra_feeds: env("NEWS_FEEDS", "")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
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

/// Tâches planifiées (cron à 6 champs, secondes en tête, heure UTC).
async fn schedule(st: Arc<AppState>) -> Result<()> {
    let sched = JobScheduler::new().await?;
    let s = st.clone();
    if !env("FOOTBALL_DATA_TOKEN", "").is_empty() {
        sched
            .add(Job::new_async(
                env("CRON_FIXTURES", "0 0 5 * * *").as_str(),
                move |_, _| {
                    let s = s.clone();
                    Box::pin(async move {
                        for l in League::ALL {
                            if let Err(e) = football::refresh(&s.db, &s.fd, l).await {
                                tracing::error!("calendrier {} : {e:#}", l.code());
                            }
                        }
                    })
                },
            )?)
            .await?;
    } else {
        tracing::warn!("pas de FOOTBALL_DATA_TOKEN : calendrier et classements désactivés");
    }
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
    sched.start().await?;
    Ok(())
}
