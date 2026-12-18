//! Synchro avec le compte MPG de l'utilisateur (api.mpg.football, jeton Auth0 du site MPG).
//!
//! MPG a fermé la connexion par mot de passe (`/user/sign-in` répond `legacySignInDisabled`) :
//! le jeton vient du navigateur, par le favori de l'onglet Équipes. On ne le garde pas.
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

/// Importe les équipes MPG de l'utilisateur comme effectifs. Le stock d'atouts saisi est gardé.
pub async fn sync(db: &Db, owner: &str, token: &str) -> Result<Value> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let dash = get(&http, token, "/dashboard").await?;
    let tiles = dash["orderedTiles"].as_array().context("tableau de bord MPG inattendu")?;
    let mut imported = vec![];
    let mut skipped = vec![];
    for t in tiles {
        let name = t["name"].as_str().unwrap_or("Équipe MPG");
        let kind = t["type"].as_str().unwrap_or("");
        let league = t["championshipId"].as_i64().and_then(league_of);
        // ponytail: tournois seulement ; les ligues (division) seront ajoutées sur un compte qui en a, pour voir leur format
        let (Some(league), "tournament", Some(tid)) = (league, kind, t["tournamentId"].as_str()) else {
            skipped.push(json!({"name": name, "type": kind}));
            continue;
        };
        let team = get(&http, token, &format!("/tournament/{tid}/team")).await?;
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
        let id: String = format!("mpg-{}", t["shortId"].as_str().unwrap_or(tid))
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
        let d = SquadDoc { id: id.clone(), league, name, ids, owner: Some(owner.into()), bonuses };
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
