//! Actus : recherches Google Actualités en RSS par club + flux perso ; détection de
//! blessures, suspensions, retours par mots-clés (fr/en/es) et rattachement aux joueurs.

use crate::db::{Db, NewsDoc};
use crate::domain::*;
use crate::mpgstats::standings;
use crate::ingest::norm;
use anyhow::Result;
use bson::doc;
use chrono::{DateTime, Duration, Utc};
use futures::TryStreamExt;
use once_cell::sync::Lazy;
use regex::Regex;

/// L'ordre compte : la première étiquette qui correspond donne le signal joueur.
/// (étiquette, motif, effet sur le joueur : None = aucun, Some(None) = efface le signal)
type Tag = (&'static str, Regex, Option<Option<NewsFlag>>);
static TAGS: Lazy<Vec<Tag>> = Lazy::new(|| {
    let r = |s: &str| Regex::new(&format!("(?i){s}")).unwrap();
    vec![
        (
            "suspension",
            r(r"(suspendu|suspension|carton rouge|expuls|suspended|\bban\b|sancionad|expulsad)"),
            Some(Some(NewsFlag::Suspended)),
        ),
        (
            "blessure",
            r(
                r"(bless[ée]|blessure|forfait|indisponible|ligament|injur|ruled out|sidelined|lesi[oó]n|lesionad|\bbaja\b)",
            ),
            Some(Some(NewsFlag::Injured)),
        ),
        (
            "incertain",
            r(r"(incertain|doute|touch[ée]|g[eê]n[ée]|doubt|fitness test|duda)"),
            Some(Some(NewsFlag::Doubtful)),
        ),
        // un retour efface le signal
        (
            "retour",
            r(r"(de retour|reprend|r[ée]int[eè]gr|returns?|back in|vuelve|recuperad)"),
            Some(None),
        ),
        (
            "transfert",
            r(r"(transfert|mercato|recrue|transfer|signs|fichaje)"),
            None,
        ),
        (
            "compo",
            r(r"(compo probable|composition|line-?up|team news|alineaci[oó]n)"),
            None,
        ),
    ]
});

pub async fn refresh(db: &Db, l: League, extra_feeds: &[String]) -> Result<serde_json::Value> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("mpg-coach/1.0")
        .build()?;
    let (lang, country) = l.locale();
    let google = |q: &str| {
        format!(
            "https://news.google.com/rss/search?q={}&hl={lang}&gl={country}&ceid={country}:{lang}",
            urlencoding::encode(q)
        )
    };
    let teams = standings(db, l).await?;
    let mut feeds: Vec<(String, Option<String>)> = teams
        .iter()
        .map(|t| {
            (
                google(&format!(
                    "\"{}\" {}",
                    if t.short_name.is_empty() {
                        &t.name
                    } else {
                        &t.short_name
                    },
                    l.name()
                )),
                Some(t.mpg_code.clone()),
            )
        })
        .collect();
    feeds.push((google(&format!("{} blessés suspendus", l.name())), None));
    feeds.extend(extra_feeds.iter().map(|u| (u.clone(), None)));

    let roster: Vec<(String, String, String)> = db
        .players_of(l)
        .await?
        .into_iter()
        .map(|p| {
            let parts: Vec<String> = norm(&p.name).split(' ').map(str::to_string).collect();
            let key = if parts.len() > 1 {
                parts[1..].join(" ")
            } else {
                parts[0].clone()
            };
            (p.id, p.club, key)
        })
        .collect();

    let (mut added, mut flagged) = (0, 0);
    for (url, club) in feeds {
        let channel = match async {
            rss::Channel::read_from(&http.get(&url).send().await?.bytes().await?[..])
                .map_err(anyhow::Error::from)
        }
        .await
        {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("flux ignoré ({e}) : {url}");
                continue;
            }
        };
        for it in channel.items().iter().take(25) {
            let (Some(link), Some(title)) = (it.link(), it.title()) else {
                continue;
            };
            if db.news.find_one(doc! {"link": link}).await?.is_some() {
                continue;
            }
            let t = format!(" {} ", norm(title));
            let tags: Vec<String> = TAGS
                .iter()
                .filter(|(_, re, _)| re.is_match(title))
                .map(|(n, _, _)| n.to_string())
                .collect();
            let player_ids: Vec<String> = roster
                .iter()
                .filter(|(_, c, k)| {
                    club.as_ref().is_none_or(|cl| cl == c)
                        && k.len() > 3
                        && t.contains(&format!(" {k} "))
                })
                .map(|(id, _, _)| id.clone())
                .collect();
            let clubs = match &club {
                Some(c) => vec![c.clone()],
                None => teams
                    .iter()
                    .filter(|tm| {
                        t.contains(&format!(
                            " {} ",
                            norm(if tm.short_name.is_empty() {
                                &tm.name
                            } else {
                                &tm.short_name
                            })
                        ))
                    })
                    .map(|tm| tm.mpg_code.clone())
                    .collect(),
            };
            let published = it
                .pub_date()
                .and_then(|d| DateTime::parse_from_rfc2822(d).ok())
                .map_or_else(Utc::now, |d| d.with_timezone(&Utc));
            // un seul joueur cité + mot-clé + actu récente => signal posé sur le joueur
            if player_ids.len() == 1
                && Utc::now() - published < Duration::days(5)
                && let Some((_, _, Some(flag))) = TAGS
                    .iter()
                    .find(|(_, re, f)| f.is_some() && re.is_match(title))
            {
                db.set_news_flag(&player_ids[0], *flag).await?;
                flagged += 1;
            }
            db.news
                .insert_one(NewsDoc {
                    link: link.into(),
                    league: l,
                    title: title.into(),
                    source: it
                        .source()
                        .and_then(|s| s.title())
                        .unwrap_or(channel.title())
                        .into(),
                    published_at: published,
                    clubs,
                    player_ids,
                    tags,
                })
                .await?;
            added += 1;
        }
    }
    tracing::info!("{} : {added} actus, {flagged} signaux joueurs", l.code());
    Ok(serde_json::json!({"added": added, "flagged": flagged}))
}

pub async fn list(
    db: &Db,
    l: League,
    club: Option<String>,
    player: Option<String>,
    tag: Option<String>,
) -> Result<Vec<NewsDoc>> {
    let mut q = doc! {"league": l.code()};
    if let Some(c) = club {
        q.insert("clubs", c);
    }
    if let Some(p) = player {
        q.insert("playerIds", p);
    }
    if let Some(t) = tag {
        q.insert("tags", t);
    }
    Ok(db
        .news
        .find(q)
        .sort(doc! {"publishedAt": -1})
        .limit(80)
        .await?
        .try_collect()
        .await?)
}
