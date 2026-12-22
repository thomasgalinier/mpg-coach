//! Synchro avec le compte MPG de l'utilisateur (api.mpg.football, jeton Auth0 du site MPG).
//!
//! MPG a fermé la connexion par mot de passe (`/user/sign-in` répond `legacySignInDisabled`) :
//! le jeton vient du navigateur, par le favori de l'onglet Équipes. Il est gardé sur le compte
//! jusqu'à son expiration (30 jours) pour synchroniser depuis le téléphone, et effaçable.
//! Les joueurs MPG (`mpg_championship_player_{k}`) se relient aux nôtres par `mpg_id` (champ `k` de MPG Stats).

use crate::db::{Db, DraftDoc, DraftPlayer, SaleDoc, SquadDoc};
use crate::domain::League;
use anyhow::{Context, Result, bail};
use bson::doc;
use futures::TryStreamExt;
use serde::Serialize;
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

/// Charge utile d'un jeton JWT, sans vérifier la signature : c'est MPG qui la vérifie.
fn claims(token: &str) -> Option<Value> {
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
    serde_json::from_slice(&bits).ok()
}

/// Date d'expiration (`exp`, secondes Unix) du jeton.
pub fn token_exp(token: &str) -> Option<i64> {
    claims(token)?["exp"].as_i64()
}

/// Émetteur du jeton (`iss`) : l'adresse Auth0 de MPG, où se renouvelle le jeton.
pub fn token_iss(token: &str) -> Option<String> {
    claims(token)?["iss"].as_str().filter(|i| i.starts_with("https://")).map(String::from)
}

/// Renouvelle le jeton avec le refresh token (Auth0). Renvoie le nouveau jeton, son expiration et le
/// refresh token à garder (Auth0 le renouvelle à chaque usage). Un 4xx veut dire refresh token périmé ou révoqué.
pub async fn refresh(iss: &str, client_id: &str, refresh_token: &str) -> Result<(String, i64, String)> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build()?;
    let r = http
        .post(format!("{}/oauth/token", iss.trim_end_matches('/')))
        .json(&serde_json::json!({"grant_type": "refresh_token", "client_id": client_id, "refresh_token": refresh_token}))
        .send()
        .await?;
    let status = r.status();
    if status.is_client_error() {
        bail!("connexion MPG expirée : relancez le favori sur mpg.football");
    }
    if !status.is_success() {
        bail!("renouvellement MPG : HTTP {}", status.as_u16());
    }
    let v: Value = r.json().await?;
    let access = v["access_token"].as_str().context("renouvellement MPG sans jeton")?.to_string();
    let exp = token_exp(&access).context("jeton MPG renouvelé illisible")?;
    let next = v["refresh_token"].as_str().unwrap_or(refresh_token).to_string();
    Ok((access, exp, next))
}

/// Id numérique d'un joueur MPG (`mpg_championship_player_{k}`).
fn pid(id: &str) -> Option<i64> {
    id.rsplit('_').next()?.parse().ok()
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

/// Ma division de la saison en cours et mon équipe : `usersTeams[me]` est l'id de l'équipe en saison,
/// son numéro pendant le mercato (l'id se déduit alors de celui de la division). None sans division.
async fn my_division(http: &reqwest::Client, token: &str, me: &str, league_id: &str) -> Result<Option<(String, String, Value)>> {
    let league = get(http, token, &format!("/league/{league_id}")).await?;
    for div in league["divisionsIds"].as_array().into_iter().flatten().filter_map(|d| d.as_str()) {
        let d = get(http, token, &format!("/division/{div}")).await?;
        let team_id = match &d["usersTeams"][me] {
            Value::String(t) => t.clone(),
            Value::Number(n) => format!("{}_{n}", div.replacen("mpg_division_", "mpg_team_", 1)),
            _ => continue,
        };
        return Ok(Some((div.to_string(), team_id, d)));
    }
    Ok(None)
}

/// Équipe de l'utilisateur dans une ligue : son équipe (`usersTeams`) dans `teams/division`,
/// avec le stock d'atouts de départ de la ligue (`gameSettings.bonusesRules`) sous `bonusesRules`.
/// None tant que le mercato n'a pas créé les équipes.
async fn league_team(http: &reqwest::Client, token: &str, me: &str, league_id: &str) -> Result<Option<Value>> {
    let Some((div, team_id, d)) = my_division(http, token, me, league_id).await? else { return Ok(None) };
    let teams = get(http, token, &format!("/teams/division/{div}")).await?;
    let mut team = teams.as_array().into_iter().flatten().find(|t| t["id"].as_str() == Some(team_id.as_str())).cloned();
    if let Some(t) = team.as_mut().and_then(Value::as_object_mut) {
        t.insert("bonusesRules".into(), d["gameSettings"]["bonusesRules"].clone());
    }
    Ok(team)
}

/// Nos joueurs d'un championnat par id MPG : (id maison, cote).
async fn ours(db: &Db, league: crate::domain::League, mpg_ids: &[i64]) -> Result<HashMap<i64, (String, f64)>> {
    Ok(db
        .players
        .find(doc! {"league": league.code(), "mpgId": {"$in": mpg_ids}})
        .await?
        .try_collect::<Vec<_>>()
        .await?
        .into_iter()
        .filter_map(|d| Some((d.stats.mpg_id?, (d.stats.id, d.stats.cote))))
        .collect())
}

/// Draft d'une ligue en mercato : mes achats et leur prix, ceux des autres managers, le tour en cours.
/// Les prix observés alimentent `sales` (ils remplacent ceux de la synchro précédente de cette division).
/// None si la ligue n'a pas encore de division.
async fn league_draft(db: &Db, http: &reqwest::Client, token: &str, me: &str, owner: &str, league: crate::domain::League, tile: &Value, league_id: &str) -> Result<Option<Value>> {
    let Some((div, team_id, d)) = my_division(http, token, me, league_id).await? else { return Ok(None) };
    let teams = get(http, token, &format!("/teams/division/{div}")).await?;
    let teams: &[Value] = teams.as_array().map(Vec::as_slice).unwrap_or_default();
    let short = tile["shortId"].as_str().unwrap_or(league_id);
    let draft_id: String = format!("mpg-{short}").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
    let all: Vec<i64> = teams.iter().flat_map(squad_ids).collect();
    let ours = ours(db, league, &all).await?;
    let managers = d["usersTeams"].as_object().map_or(2, |m| m.len()).max(2) as u32;
    let (mut owned, mut taken, mut sales, mut mine_ids) = (vec![], vec![], vec![], std::collections::HashSet::new());
    for t in teams {
        let mine = t["id"].as_str() == Some(team_id.as_str());
        let by = ["name", "abbreviation", "userId"].iter().find_map(|k| t[*k].as_str()).map(String::from);
        for (k, v) in t["squad"].as_object().into_iter().flatten() {
            let Some((id, cote)) = pid(k).and_then(|n| ours.get(&n)) else { continue };
            let price = v["price"].as_f64();
            if let Some(p) = price.filter(|p| *p > 0.0) {
                if mine {
                    mine_ids.insert(id.clone());
                }
                sales.push(SaleDoc { league, player_id: id.clone(), cote: *cote, price: p, league_size: managers, src: Some(draft_id.clone()) });
            }
            let p = DraftPlayer { id: id.clone(), price, by: if mine { None } else { by.clone() } };
            if mine { owned.push(p) } else { taken.push(p) }
        }
    }
    // une photo seulement si elle a changé (la synchro auto tourne toutes les 5 min)
    let round = d["mercatoState"]["turn"].as_i64().unwrap_or(1);
    let last = db.log.find_one(doc! {"kind": "sales", "src": &div}).sort(doc! {"at": -1}).await.ok().flatten();
    let same = last.is_some_and(|l| {
        l.get_i64("round").ok() == Some(round) && l.get_array("sales").map(|a| a.len()).ok() == Some(sales.len())
    });
    if !same {
        db.record("sales", league, doc! {
            "src": &div,
            "round": round,
            "managers": managers as i64,
            "budget": d["gameSettings"]["budget"].as_f64().unwrap_or(500.0),
            "sales": sales.iter().map(|s| doc! {"id": &s.player_id, "cote": s.cote, "price": s.price, "mine": mine_ids.contains(&s.player_id)}).collect::<Vec<_>>(),
        }).await;
    }
    // seulement les prix des autres : mes achats viennent de mes mises et gonfleraient les estimations suivantes
    // (ancien format : src = division)
    db.sales.delete_many(doc! {"src": {"$in": [&div, &draft_id]}}).await?;
    sales.retain(|s| !mine_ids.contains(&s.player_id));
    if !sales.is_empty() {
        db.sales.insert_many(sales).await?;
    }
    let id = draft_id;
    // style et règles choisis dans l'appli : conservés d'une synchro à l'autre
    let old = db.drafts.find_one(doc! {"id": &id, "owner": owner}).await?;
    let draft = DraftDoc {
        id: id.clone(),
        league,
        name: tile["name"].as_str().unwrap_or("Draft MPG").chars().take(60).collect(),
        owner: Some(owner.into()),
        managers,
        budget: d["gameSettings"]["budget"].as_f64().unwrap_or(500.0),
        style: old.as_ref().map_or("equilibre".into(), |o| o.style.clone()),
        rules: league_rules(old.map_or(Value::Null, |o| o.rules), &d["gameSettings"]),
        round: d["mercatoState"]["turn"].as_u64().unwrap_or(1) as u32,
        owned,
        taken,
        next_turn: d["mercatoState"]["nextMercatoTurn"].as_str().map(String::from),
        mpg: true,
        synced_at: Some(chrono::Utc::now().to_rfc3339()),
    };
    db.drafts.replace_one(doc! {"id": &id, "owner": owner}, &draft).upsert(true).await?;
    Ok(Some(json!({"id": id, "name": draft.name, "round": draft.round, "owned": draft.owned.len(), "taken": draft.taken.len()})))
}

/// Stock d'atouts de départ d'une ligue, aux noms de l'appli (REGLES §7). Les atouts joués ne sont pas
/// encore retirés : le stock saisi dans l'appli, une fois rempli, n'est plus écrasé par la synchro.
fn start_stock(rules: &Value) -> HashMap<String, u32> {
    [
        ("boostAllPlayers", "Zahia"),
        ("nerfAllPlayers", "Cheat code 18-26"),
        ("nerfGoalkeeper", "Suarez"),
        ("boostOnePlayer", "McDo+"),
        ("removeGoal", "Valise à Nanard"),
        ("fourStrikers", "4-2-4"),
        ("mirror", "Miroir"),
        ("blockTacticalSubs", "Tonton Pat'"),
    ]
    .into_iter()
    .filter_map(|(k, n)| Some((n.to_string(), rules[k].as_u64()? as u32)))
    .collect()
}

/// Règles d'effectif de la draft : celles choisies dans l'appli, avec l'effectif maximum de la ligue MPG
/// (`gameSettings.squadRestrictions.totalMaximumPlayers`, 18 dans la Ligue 1+ le 22/12/2026).
fn league_rules(mut rules: Value, settings: &Value) -> Value {
    let Some(max) = settings["squadRestrictions"]["totalMaximumPlayers"].as_u64().filter(|m| *m >= 18) else { return rules };
    if rules.is_null() {
        rules = serde_json::to_value(crate::domain::SquadRules::default()).unwrap_or(Value::Null);
    }
    if let Some(o) = rules.as_object_mut() {
        o.insert("sizeMax".into(), json!(max));
    }
    rules
}

/// Un camp d'un match de tournoi, vu par `/tournament/{id}/coach`.
#[derive(Debug, Clone, Serialize)]
pub struct Side {
    pub name: String,
    /// « 4-3-3 »
    pub formation: String,
    pub score: i64,
    /// ids MPG : onze de départ (places 1 à 11), puis banc
    pub xi: Vec<i64>,
    pub bench: Vec<i64>,
    pub captain: Option<i64>,
}

/// (mon camp, camp adverse) dans la réponse de `/tournament/{id}/coach`.
pub fn parse_match(c: &Value, me: &str) -> Option<(Side, Side)> {
    let m = &c["tournamentMatch"];
    let side = |s: &Value| -> Option<Side> {
        let mut slots: Vec<(u32, i64)> = s["playersOnPitch"]
            .as_object()?
            .iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, pid(v["playerId"].as_str()?)?)))
            .collect();
        slots.sort();
        Some(Side {
            name: s["username"].as_str().unwrap_or("?").into(),
            formation: s["composition"].as_str().unwrap_or("").chars().map(String::from).collect::<Vec<_>>().join("-"),
            score: s["score"].as_i64().unwrap_or(0),
            xi: slots.iter().filter(|(k, _)| *k <= 11).map(|x| x.1).collect(),
            bench: slots.iter().filter(|(k, _)| *k > 11).map(|x| x.1).collect(),
            captain: s["captain"].as_str().and_then(pid),
        })
    };
    let (home, away) = (side(&m["home"])?, side(&m["away"])?);
    Some(if m["home"]["userId"].as_str() == Some(me) { (home, away) } else { (away, home) })
}

/// Mon camp et celui de mon adversaire dans mon match de tournoi en cours.
pub async fn coach(token: &str, tournament_id: &str) -> Result<(Side, Side)> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build()?;
    let me = get(&http, token, "/user").await?["id"].as_str().context("compte MPG sans id")?.to_string();
    let c = get(&http, token, &format!("/tournament/{tournament_id}/coach")).await?;
    parse_match(&c, &me).context("match de tournoi introuvable (pas de tour en cours ?)")
}

/// Importe les équipes MPG de l'utilisateur (tournois et ligues) comme effectifs. Le stock d'atouts saisi est gardé.
pub async fn sync(db: &Db, owner: &str, token: &str) -> Result<Value> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let dash = get(&http, token, "/dashboard").await?;
    let tiles = dash["orderedTiles"].as_array().context("tableau de bord MPG inattendu")?;
    let me = get(&http, token, "/user").await?["id"].as_str().context("compte MPG sans id")?.to_string();
    let mut imported = vec![];
    let mut skipped = vec![];
    let mut drafts = vec![];
    for t in tiles {
        let name = t["name"].as_str().unwrap_or("Équipe MPG");
        let kind = t["type"].as_str().unwrap_or("");
        let league = t["championshipId"].as_i64().and_then(league_of);
        let team = match (league, kind, t["tournamentId"].as_str(), t["leagueId"].as_str()) {
            (Some(_), "tournament", Some(tid), _) => Some(get(&http, token, &format!("/tournament/{tid}/team")).await?),
            (Some(lg), "league", _, Some(lid)) => {
                // mercato en cours : on suit la draft (tour, mes achats, ceux des autres)
                if t["mercatoState"]["turn"].is_number() {
                    match league_draft(db, &http, token, &me, owner, lg, t, lid).await {
                        Ok(Some(d)) => drafts.push(d),
                        Ok(None) => {}
                        Err(e) => skipped.push(json!({"name": name, "type": "draft", "why": e.to_string()})),
                    }
                }
                league_team(&http, token, &me, lid).await?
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
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| start_stock(&team["bonusesRules"]));
        let name: String = name.chars().take(60).collect();
        imported.push(json!({"id": id, "league": league, "name": name, "players": ids.len(), "unknown": mpg_ids.len() - ids.len()}));
        let jersey = team["jerseyUrl"].as_str().filter(|u| u.starts_with("https://")).map(String::from);
        let d = SquadDoc { id: id.clone(), league, name, ids, owner: Some(owner.into()), bonuses, jersey, tournament: kind == "tournament" };
        db.squads.replace_one(doc! {"id": &id, "owner": owner}, &d).upsert(true).await?;
    }
    Ok(json!({"imported": imported, "skipped": skipped, "drafts": drafts}))
}

#[cfg(test)]
mod t {
    #[test]
    fn match_de_tournoi() {
        let side = |uid: &str, comp: &str, ids: &[u32]| {
            let pitch: serde_json::Map<String, serde_json::Value> = ids.iter().enumerate()
                .map(|(i, k)| ((i + 1).to_string(), serde_json::json!({"playerId": format!("mpg_championship_player_{k}")}))).collect();
            serde_json::json!({"userId": uid, "username": uid, "composition": comp, "score": 2, "captain": "mpg_championship_player_5", "playersOnPitch": pitch})
        };
        let c = serde_json::json!({"tournamentMatch": {
            "home": side("user_a", "343", &(1..=14).collect::<Vec<_>>()),
            "away": side("user_me", "4231", &(101..=114).collect::<Vec<_>>())}});
        let (me, opp) = super::parse_match(&c, "user_me").unwrap();
        assert_eq!((me.formation.as_str(), me.xi.len(), me.bench.len()), ("4-2-3-1", 11, 3));
        assert_eq!((opp.formation.as_str(), opp.xi[0], opp.captain), ("3-4-3", 1, Some(5)));
        assert!(super::parse_match(&serde_json::json!({}), "x").is_none());
    }

    /// Réglages de la Ligue 1+ (division du 22/12/2026) : 18 joueurs maximum, pas de Cheat code ni de Tonton Pat'.
    #[test]
    fn reglages_de_ligue() {
        let g = serde_json::json!({"squadRestrictions": {"totalMaximumPlayers": 18},
            "bonusesRules": {"boostAllPlayers": 1, "nerfAllPlayers": 0, "blockTacticalSubs": 0, "removeGoal": 1}});
        let r = super::league_rules(serde_json::Value::Null, &g);
        assert_eq!((r["sizeMax"].as_u64(), r["sizeMin"].as_u64()), (Some(18), Some(18)));
        let s = super::start_stock(&g["bonusesRules"]);
        assert_eq!((s["Zahia"], s["Cheat code 18-26"], s["Valise à Nanard"], s.len()), (1, 0, 1, 4));
    }

    #[test]
    fn ids_equipe_mpg() {
        let team = serde_json::json!({"squad": {"mpg_championship_player_200720": {"price": 18}, "mpg_championship_player_95658": {}}});
        let mut v = super::squad_ids(&team);
        v.sort();
        assert_eq!(v, vec![95658, 200720]);
    }
}
