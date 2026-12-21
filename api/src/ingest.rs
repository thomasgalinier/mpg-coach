//! Lecture des exports joueurs (MPG Stats « Télécharger », ou tout CSV/XLSX proche).
//! En-têtes reconnus de façon tolérante ; cellules composées gérées :
//! "6.32/11(6.88/4){5.95/29}", "12{24}", "64%(75%){81%}".

use crate::domain::*;
use anyhow::{Context, Result, bail};
use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::io::Cursor;
use unicode_normalization::UnicodeNormalization;

pub type Row = HashMap<String, String>;

/// Enlève accents et ponctuation : "Estéban Lepaul" -> "esteban lepaul".
pub fn norm(s: &str) -> String {
    let ascii: String = s
        .nfd()
        .filter(|c| c.is_ascii())
        .collect::<String>()
        .to_lowercase();
    ascii
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn slug(s: &str) -> String {
    norm(s).replace(' ', "-")
}

pub fn player_id(league: League, name: &str) -> String {
    format!("{}-{}", league.code(), slug(name))
}

/// Retourne les lignes du fichier, ou des joueurs déjà au format interne (JSON).
pub enum Table {
    Rows(Vec<Row>),
    Players(Vec<PlayerStats>),
}

pub fn read_table(bytes: &[u8], filename: &str, league: League) -> Result<Table> {
    let lower = filename.to_lowercase();
    if lower.ends_with(".json") {
        let mut v: Vec<serde_json::Value> =
            serde_json::from_slice(bytes).context("JSON invalide")?;
        for x in &mut v {
            x["league"] = league.code().into();
            let name = x["name"].as_str().unwrap_or_default().to_string();
            x["id"] = player_id(league, &name).into();
        }
        return Ok(Table::Players(
            serde_json::from_value(serde_json::Value::Array(v)).context("format joueur JSON")?,
        ));
    }
    if lower.ends_with(".csv") {
        let text = String::from_utf8_lossy(bytes);
        let first = text.lines().next().unwrap_or("");
        let delim = b";\t,"
            .iter()
            .copied()
            .max_by_key(|d| first.matches(*d as char).count())
            .unwrap();
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delim)
            .flexible(true)
            .from_reader(text.as_bytes());
        let headers: Vec<String> = rdr
            .headers()?
            .iter()
            .map(|h| h.trim().to_string())
            .collect();
        let mut rows = vec![];
        for rec in rdr.records() {
            let rec = rec?;
            rows.push(
                headers
                    .iter()
                    .cloned()
                    .zip(rec.iter().map(str::to_string))
                    .collect(),
            );
        }
        return Ok(Table::Rows(rows));
    }
    if lower.ends_with(".xlsx") || lower.ends_with(".xls") {
        let mut wb: Xlsx<_> =
            open_workbook_from_rs(Cursor::new(bytes.to_vec())).context("XLSX illisible")?;
        let range = wb.worksheet_range_at(0).context("classeur vide")??;
        let mut it = range.rows();
        let headers: Vec<String> = it
            .next()
            .unwrap_or(&[])
            .iter()
            .map(|c| cell(c).trim().to_string())
            .collect();
        let rows = it
            .map(|r| headers.iter().cloned().zip(r.iter().map(cell)).collect())
            .collect();
        return Ok(Table::Rows(rows));
    }
    bail!("format non pris en charge (xlsx, csv ou json)")
}

fn cell(c: &Data) -> String {
    match c {
        Data::Empty => String::new(),
        Data::Float(f) => f.to_string(),
        Data::Int(i) => i.to_string(),
        other => other.to_string(),
    }
}

static FIELDS: Lazy<Vec<(&'static str, Regex)>> = Lazy::new(|| {
    [
        ("name", r"^(joueur|nom|player|name)$"),
        ("position", r"^(poste|position|pos)$"),
        ("club", r"^(club|equipe|team)$"),
        ("cote", r"^(cote|prix|q|quotation|price)$"),
        ("avgNote", r"^(note|moy|moyenne|moy note|average|avg)$"),
        ("nbNotes", r"^(nb notes?|matchs?|notes|apps)$"),
        ("tituRate", r"^(titu|titularisations?)$"),
        ("goals", r"^(buts?|goals?)$"),
        ("lastNotes", r"^(journees|forme|dernieres notes)$"),
        ("injury", r"^(indispo|blessure|injury)$"),
    ]
    .into_iter()
    .map(|(k, r)| (k, Regex::new(r).unwrap()))
    .collect()
});

fn num(s: &str) -> f64 {
    static N: Lazy<Regex> = Lazy::new(|| Regex::new(r"-?\d+(\.\d+)?").unwrap());
    N.find(&s.replace(',', "."))
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(0.0)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseReport {
    pub players: Vec<PlayerStats>,
    pub mapping: HashMap<&'static str, Option<String>>,
    pub skipped: Vec<(usize, &'static str)>,
}

pub fn parse_players(rows: &[Row], league: League) -> ParseReport {
    let headers: Vec<&String> = rows.first().map(|r| r.keys().collect()).unwrap_or_default();
    let mapping: HashMap<&'static str, Option<String>> = FIELDS
        .iter()
        .map(|(k, re)| {
            (
                *k,
                headers
                    .iter()
                    .find(|h| re.is_match(&norm(h)))
                    .map(|h| h.to_string()),
            )
        })
        .collect();
    let get = |r: &Row, f: &str| {
        mapping[f]
            .as_ref()
            .and_then(|h| r.get(h))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    static NOTE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\s*([\d.,]+)(?:\s*/\s*(\d+))?").unwrap());
    static PREV: Lazy<Regex> = Lazy::new(|| Regex::new(r"\{([\d.,]+)").unwrap());

    let mut players = vec![];
    let mut skipped = vec![];
    for (i, r) in rows.iter().enumerate() {
        let name = get(r, "name");
        let pos = Position::parse(&get(r, "position"));
        let club = get(r, "club").to_uppercase();
        let (Some(pos), false, false) = (pos, name.is_empty(), club.is_empty()) else {
            skipped.push((
                i + 2,
                if name.is_empty() {
                    "nom manquant"
                } else if pos.is_none() {
                    "poste inconnu"
                } else {
                    "club manquant"
                },
            ));
            continue;
        };
        let note = get(r, "avgNote");
        let caps = NOTE.captures(&note);
        let titu = num(&get(r, "tituRate"));
        let inj = get(r, "injury");
        players.push(PlayerStats {
            id: player_id(league, &name),
            league,
            club,
            club_logo: None,
            club_jersey: None,
            position: pos,
            cote: num(&get(r, "cote")),
            avg_note: caps.as_ref().map_or(0.0, |c| num(&c[1])),
            nb_notes: caps
                .as_ref()
                .and_then(|c| c.get(2))
                .map_or_else(|| num(&get(r, "nbNotes")), |m| num(m.as_str()))
                as u32,
            prev_avg_note: PREV.captures(&note).map(|c| num(&c[1])),
            // l'export ne donne pas le nombre de matchs de la saison passée : une demi-saison
            prev_nb_notes: if PREV.is_match(&note) { 19 } else { 0 },
            titu_rate: if titu > 1.0 { titu / 100.0 } else { titu },
            // l'export ne donne que les titularisations
            play_rate: if titu > 1.0 { titu / 100.0 } else { titu },
            goals: num(&get(r, "goals")) as u32,
            last_notes: get(r, "lastNotes")
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            injury: (!inj.is_empty()).then_some(inj),
            news_flag: None,
            auction_avg: None,
            mpg_id: None,
            auction: None,
            name,
        });
    }
    ParseReport {
        players,
        mapping,
        skipped,
    }
}

/// Lit un fichier et renvoie les joueurs (format interne ou export).
pub fn load(bytes: &[u8], filename: &str, league: League) -> Result<ParseReport> {
    Ok(match read_table(bytes, filename, league)? {
        Table::Players(players) => ParseReport {
            players,
            mapping: HashMap::new(),
            skipped: vec![],
        },
        Table::Rows(rows) => parse_players(&rows, league),
    })
}
