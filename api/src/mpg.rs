//! Synchro avec le compte MPG de l'utilisateur (api.mpg.football, jeton Auth0 du site MPG).
//!
//! MPG a fermé la connexion par mot de passe (`/user/sign-in` répond `legacySignInDisabled`) :
//! le jeton vient du navigateur, par le favori de l'onglet Équipes. Il est gardé sur le compte
//! jusqu'à son expiration (30 jours) pour synchroniser depuis le téléphone, et effaçable.
//! Les joueurs MPG (`mpg_championship_player_{k}`) se relient aux nôtres par `mpg_id` (champ `k` de MPG Stats).

use crate::db::{Db, SquadDoc};
use crate::domain::League;
use anyhow::{Context, Result, bail};
use bson::doc;
use futures::TryStreamExt;
use serde_json::{Value, json};
use std::collections::HashMap;

const API: &str = "https://api.mpg.football";

fn league_of(championship: i64) -> Option<League> {
    Some(match championship {
        1 => League::L1,
        2 => League::PL,
        3 => League::LIGA,
        4 => League::L2,
        5 => League::SA,
        6 => League::LDC,
        7 => League::LS,
        _ => return None,
    })
}

async fn get(http: &reqwest::Client, token: &str, path: &str) -> Result<Value> {
    let r = http.get(format!("{API}{path}")).bearer_auth(token).send().await?;
    match r.status().as_u16() {
        200 => Ok(r.json().await?),
        401 | 403 => bail!("jeton MPG refusé : reconnectez-vous sur mpg.football puis relancez le favori"),
        s => bail!("MPG {path} : HTTP {s}"),
    }
}

/// Date d'expiration (`exp`, secondes Unix) lue dans la charge utile du jeton JWT, sans vérifier la signature :
/// c'est MPG qui la vérifie.
pub fn token_exp(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let mut bits = Vec::with_capacity(payload.len() * 3 / 4);
    let (mut acc, mut n) = (0u32, 0);
    for c in payload.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            bits.push((acc >> n) as u8);
        }
    }
    serde_json::from_slice::<Value>(&bits).ok()?["exp"].as_i64()
}

/// Ids des joueurs d'une équipe MPG (`squad` : objet indexé par id MPG).
fn squad_ids(team: &Value) -> Vec<i64> {
    team["squad"]
        .as_object()
        .map(|m| {
            m.keys()
                .filter_map(|k| k.rsplit('_').next()?.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Équipe de l'utilisateur dans une ligue : sa division de la saison en cours (`divisionsIds`),
/// puis son équipe (`usersTeams`) dans `teams/division`. None tant que le mercato n'a pas créé les divisions.
async fn league_team(http: &reqwest::Client, token: &str, me: &str, league_id: &str) -> Result<Option<Value>> {
    let league = get(http, token, &format!("/league/{league_id}")).await?;
    for div in league["divisionsIds"].as_array().into_iter().flatten().filter_map(|d| d.as_str()) {
        let d = get(http, token, &format!("/division/{div}")).await?;
        let Some(team_id) = d["usersTeams"][me].as_str() else { continue };
        let teams = get(http, token, &format!("/teams/division/{div}")).await?;
        return Ok(teams.as_array().into_iter().flatten().find(|t| t["id"].as_str() == Some(team_id)).cloned());
    }
    Ok(None)
}

/// Importe les équipes MPG de l'utilisateur (tournois et ligues) comme effectifs. Le stock d'atouts saisi est gardé.
pub async fn sync(db: &Db, owner: &str, token: &str) -> Result<Value> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let dash = get(&http, token, "/dashboard").await?;
    let tiles = dash["orderedTiles"].as_array().context("tableau de bord MPG inattendu")?;
    let mut me: Option<String> = None;
    let mut imported = vec![];
    let mut skipped = vec![];
    for t in tiles {
        let name = t["name"].as_str().unwrap_or("Équipe MPG");
        let kind = t["type"].as_str().unwrap_or("");
        let league = t["championshipId"].as_i64().and_then(league_of);
        let team = match (league, kind, t["tournamentId"].as_str(), t["leagueId"].as_str()) {
            (Some(_), "tournament", Some(tid), _) => Some(get(&http, token, &format!("/tournament/{tid}/team")).await?),
            (Some(_), "league", _, Some(lid)) => {
                if me.is_none() {
                    me = get(&http, token, "/user").await?["id"].as_str().map(String::from);
                }
                league_team(&http, token, me.as_deref().context("compte MPG sans id")?, lid).await?
            }
            _ => None,
        };
        let (Some(league), Some(team)) = (league, team) else {
            let why = if kind == "league" { "mercato pas encore commencé" } else { "pas géré" };
            skipped.push(json!({"name": name, "type": kind, "why": why}));
            continue;
        };
        let mpg_ids = squad_ids(&team);
        let ours: HashMap<i64, String> = db
            .players
            .find(doc! {"league": league.code(), "mpgId": {"$in": &mpg_ids}})
            .await?
            .try_collect::<Vec<_>>()
            .await?
            .into_iter()
            .filter_map(|d| Some((d.stats.mpg_id?, d.stats.id)))
            .collect();
        let ids: Vec<String> = mpg_ids.iter().filter_map(|k| ours.get(k).cloned()).collect();
        let id: String = format!("mpg-{}", t["shortId"].as_str().unwrap_or(name))
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(40)
            .collect();
        let bonuses = db
            .squads
            .find_one(doc! {"id": &id, "owner": owner})
            .await?
            .map(|s| s.bonuses)
            .unwrap_or_default();
        let name: String = name.chars().take(60).collect();
        imported.push(json!({"id": id, "league": league, "name": name, "players": ids.len(), "unknown": mpg_ids.len() - ids.len()}));
        let jersey = team["jerseyUrl"].as_str().filter(|u| u.starts_with("https://")).map(String::from);
        let d = SquadDoc { id: id.clone(), league, name, ids, owner: Some(owner.into()), bonuses, jersey, tournament: kind == "tournament" };
        db.squads.replace_one(doc! {"id": &id, "owner": owner}, &d).upsert(true).await?;
    }
    Ok(json!({"imported": imported, "skipped": skipped}))
}

#[cfg(test)]
mod t {
    #[test]
    fn ids_equipe_mpg() {
        let team = serde_json::json!({"squad": {"mpg_championship_player_200720": {"price": 18}, "mpg_championship_player_95658": {}}});
        let mut v = super::squad_ids(&team);
        v.sort();
        assert_eq!(v, vec![95658, 200720]);
    }
}
