//! Documents MongoDB et accès aux collections.

use crate::domain::*;
use anyhow::Result;
use bson::serde_helpers::chrono_datetime_as_bson_datetime;
use chrono::{DateTime, Utc};
use futures::TryStreamExt;
use mongodb::{Collection, Database, IndexModel, bson::doc, options::IndexOptions};
use serde::{Deserialize, Serialize};

/// Un signal d'actu (blessure, suspension…) expire au bout de 7 jours.
const FLAG_TTL_DAYS: i64 = 7;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDoc {
    #[serde(flatten)]
    pub stats: PlayerStats,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub cote_history: Vec<CotePoint>,
    #[serde(default, with = "opt_date")]
    pub news_flag_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CotePoint {
    #[serde(with = "chrono_datetime_as_bson_datetime")]
    pub date: DateTime<Utc>,
    pub cote: f64,
}

/// Club et sa ligne au classement (source MPG Stats).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamDoc {
    pub league: League,
    /// id club MPG Stats
    pub club_id: i64,
    pub name: String,
    pub short_name: String,
    /// code club MPG (ex. OM), le même que celui des joueurs
    pub mpg_code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    pub position: i64,
    pub played: i64,
    pub points: i64,
    pub goal_diff: i64,
    pub goals_for: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDoc {
    /// id match MPG Stats
    pub id: i64,
    pub league: League,
    pub matchday: i64,
    #[serde(with = "chrono_datetime_as_bson_datetime")]
    pub utc_date: DateTime<Utc>,
    /// SCHEDULED ou FINISHED
    pub status: String,
    pub home_club_id: i64,
    pub away_club_id: i64,
    pub home_name: String,
    pub away_name: String,
    pub home_goals: Option<i64>,
    pub away_goals: Option<i64>,
    /// probabilités (dom, nul, ext) tirées des cotes des bookmakers, quand MPG Stats les a
    #[serde(default)]
    pub odds: Option<[f64; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsDoc {
    pub link: String,
    pub league: League,
    pub title: String,
    pub source: String,
    #[serde(with = "chrono_datetime_as_bson_datetime")]
    pub published_at: DateTime<Utc>,
    pub clubs: Vec<String>,
    pub player_ids: Vec<String>,
    /// blessure, suspension, incertain, retour, transfert, compo
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleDoc {
    pub league: League,
    pub player_id: String,
    pub cote: f64,
    pub price: f64,
    pub league_size: u32,
    /// draft d'où viennent les prix (id de la draft ; remplacés à chaque synchro MPG)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

/// Un joueur d'une draft : acheté par moi (`owned`) ou parti chez un autre manager (`taken`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftPlayer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    /// manager qui l'a acheté (synchro MPG)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// Une draft (mercato aux enchères) suivie : saisie à la main ou synchronisée depuis MPG.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftDoc {
    pub id: String,
    pub league: League,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub managers: u32,
    pub budget: f64,
    pub style: String,
    /// règles d'effectif choisies dans l'éditeur du front (Null : valeurs par défaut)
    #[serde(default)]
    pub rules: serde_json::Value,
    pub round: u32,
    #[serde(default)]
    pub owned: Vec<DraftPlayer>,
    #[serde(default)]
    pub taken: Vec<DraftPlayer>,
    /// prochain tour de mercato MPG (ISO 8601)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_turn: Option<String>,
    /// draft venue de la synchro MPG
    #[serde(default)]
    pub mpg: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<String>,
}

mod opt_date {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Option<DateTime<Utc>>, s: S) -> Result<S::Ok, S::Error> {
        v.map(bson::DateTime::from_chrono).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DateTime<Utc>>, D::Error> {
        Ok(Option::<bson::DateTime>::deserialize(d)?.map(|x| x.to_chrono()))
    }
}

/// Effectif nommé d'un championnat (plusieurs par championnat).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SquadDoc {
    pub id: String,
    pub league: League,
    pub name: String,
    #[serde(default)]
    pub ids: Vec<String>,
    /// id du compte propriétaire (auth.rs)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// stock d'atouts de cette équipe (REGLES §7), par nom d'atout
    #[serde(default)]
    pub bonuses: std::collections::HashMap<String, u32>,
    /// maillot de l'équipe MPG synchronisée
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jersey: Option<String>,
    /// équipe de tournoi (REGLES §10) plutôt que de ligue : compo et atouts différents
    #[serde(default)]
    pub tournament: bool,
}

#[derive(Clone)]
pub struct Db {
    pub squads: Collection<SquadDoc>,
    pub drafts: Collection<DraftDoc>,
    pub users: Collection<bson::Document>,
    pub sessions: Collection<bson::Document>,
    pub players: Collection<PlayerDoc>,
    pub teams: Collection<TeamDoc>,
    pub matches: Collection<MatchDoc>,
    pub news: Collection<NewsDoc>,
    pub sales: Collection<SaleDoc>,
    /// journal des mercatos réels, jamais effacé : `kind` = "sales" (prix observés à chaque synchro)
    /// ou "plan" (ce que le plan d'enchères a proposé). Sert à calibrer les prix et la marge.
    pub log: Collection<bson::Document>,
}

impl Db {
    pub async fn connect(url: &str) -> Result<Self> {
        let client = mongodb::Client::with_uri_str(url).await?;
        let db: Database = client
            .default_database()
            .unwrap_or_else(|| client.database("mpg"));
        let me = Self {
            squads: db.collection("squads"),
            drafts: db.collection("drafts"),
            users: db.collection("users"),
            sessions: db.collection("sessions"),
            players: db.collection("players"),
            teams: db.collection("clubs"),
            matches: db.collection("fixtures"),
            news: db.collection("news"),
            sales: db.collection("sales"),
            log: db.collection("mercato_log"),
        };
        // anciennes collections football-data (index uniques sur fdId), remplacées par clubs et fixtures
        for old in ["teams", "matches"] {
            db.collection::<bson::Document>(old).drop().await?;
        }
        let unique = || IndexOptions::builder().unique(true).build();
        for (c, k) in [(&me.users, "email"), (&me.users, "id"), (&me.sessions, "hash")] {
            c.create_index(IndexModel::builder().keys(doc! {k: 1}).options(unique()).build()).await?;
        }
        // Mongo supprime seul les sessions expirées
        let ttl = IndexOptions::builder().expire_after(std::time::Duration::ZERO).build();
        me.sessions.create_index(IndexModel::builder().keys(doc! {"expires": 1}).options(ttl).build()).await?;
        // ancienne connexion par lien magique
        db.collection::<bson::Document>("logins").drop().await?;
        me.squads.create_index(IndexModel::builder().keys(doc! {"owner": 1}).build()).await?;
        me.drafts.create_index(IndexModel::builder().keys(doc! {"owner": 1, "id": 1}).options(unique()).build()).await?;
        me.squads
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"id": 1})
                    .options(unique())
                    .build(),
            )
            .await?;
        me.players
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"id": 1})
                    .options(unique())
                    .build(),
            )
            .await?;
        me.players
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"league": 1, "club": 1})
                    .build(),
            )
            .await?;
        me.teams
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"league": 1, "clubId": 1})
                    .options(unique())
                    .build(),
            )
            .await?;
        me.matches
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"league": 1, "id": 1})
                    .options(unique())
                    .build(),
            )
            .await?;
        me.matches
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"league": 1, "utcDate": 1})
                    .build(),
            )
            .await?;
        me.log.create_index(IndexModel::builder().keys(doc! {"kind": 1, "league": 1, "at": -1}).build()).await?;
        me.news
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"link": 1})
                    .options(unique())
                    .build(),
            )
            .await?;
        me.news
            .create_index(
                IndexModel::builder()
                    .keys(doc! {"league": 1, "publishedAt": -1})
                    .build(),
            )
            .await?;
        Ok(me)
    }

    /// Joueurs d'un championnat, signaux d'actu expirés retirés.
    pub async fn players_of(&self, l: League) -> Result<Vec<PlayerStats>> {
        let docs: Vec<PlayerDoc> = self
            .players
            .find(doc! {"league": l.code()})
            .await?
            .try_collect()
            .await?;
        let now = Utc::now();
        Ok(docs
            .into_iter()
            .map(|mut d| {
                let fresh = d
                    .news_flag_at
                    .is_some_and(|t| (now - t).num_days() < FLAG_TTL_DAYS);
                if !fresh {
                    d.stats.news_flag = None;
                }
                d.stats
            })
            .collect())
    }

    /// Insère ou met à jour ; historise la cote quand elle change ; garde le signal d'actu.
    pub async fn upsert_players(
        &self,
        list: Vec<PlayerStats>,
        source: &str,
    ) -> Result<(u32, u32, u32)> {
        let (mut created, mut updated, mut changes) = (0, 0, 0);
        let now = Utc::now();
        for mut p in list {
            let prev = self.players.find_one(doc! {"id": &p.id}).await?;
            let mut history = prev
                .as_ref()
                .map(|d| d.cote_history.clone())
                .unwrap_or_default();
            if prev.as_ref().is_none_or(|d| d.stats.cote != p.cote) {
                history.push(CotePoint {
                    date: now,
                    cote: p.cote,
                });
                if prev.is_some() {
                    changes += 1;
                }
            }
            p.news_flag = prev.as_ref().and_then(|d| d.stats.news_flag);
            let d = PlayerDoc {
                stats: p,
                source: source.into(),
                cote_history: history,
                news_flag_at: prev.as_ref().and_then(|d| d.news_flag_at),
            };
            self.players
                .replace_one(doc! {"id": &d.stats.id}, &d)
                .upsert(true)
                .await?;
            if prev.is_some() {
                updated += 1
            } else {
                created += 1
            }
        }
        Ok((created, updated, changes))
    }

    pub async fn set_news_flag(&self, id: &str, flag: Option<NewsFlag>) -> Result<()> {
        let v = mongodb::bson::to_bson(&flag)?;
        let at = flag.map(|_| mongodb::bson::DateTime::now());
        self.players
            .update_one(
                doc! {"id": id},
                doc! {"$set": {"newsFlag": v, "newsFlagAt": at}},
            )
            .await?;
        Ok(())
    }

    /// Ajoute une entrée au journal. Un échec ne doit jamais bloquer la synchro ni le plan.
    pub async fn record(&self, kind: &str, league: League, mut d: bson::Document) {
        d.insert("kind", kind);
        d.insert("league", league.code());
        d.insert("at", bson::DateTime::now());
        if let Err(e) = self.log.insert_one(d).await {
            eprintln!("journal du mercato : {e}");
        }
    }

    /// Prix payés par les autres managers dans une draft (pas les miens : ils viennent de mes propres mises).
    pub async fn sales_of(&self, l: League, draft: &str) -> Result<Vec<SaleDoc>> {
        Ok(self
            .sales
            .find(doc! {"league": l.code(), "src": draft})
            .await?
            .try_collect()
            .await?)
    }
}
