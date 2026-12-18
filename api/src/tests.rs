//! Tests des optimiseurs, du scoring et de la lecture des exports, sur les données Ligue 1 réelles.
use crate::domain::*;
use crate::ingest;
use crate::optimizer::*;
use crate::scoring::*;
use std::time::Instant;

fn pool() -> Vec<Scored> {
    let bytes = std::fs::read("seed/l1-2026-12-17.json").unwrap();
    ingest::load(&bytes, "seed.json", League::L1)
        .unwrap()
        .players
        .into_iter()
        .map(|p| score(p, None, &DEFAULT_WEIGHTS))
        .collect()
}

fn tournament(pool: &[Scored], budget: f64, locked: &[String], excluded: &[String]) -> SquadResult {
    let rules = SquadRules::default();
    optimize_squad(SquadInput {
        pool,
        budget,
        rules: &rules,
        price: &|s| s.p.cote,
        locked,
        excluded,
        max_per_club: 0,
    })
}

#[test]
fn tournoi_effectif_valide_sous_budget() {
    let pool = pool();
    let t0 = Instant::now();
    let r = tournament(&pool, 500.0, &[], &[]);
    println!(
        "{} joueurs, {} M€, valeur {}, {:?}",
        r.players.len(),
        r.total_cost,
        r.total_value,
        t0.elapsed()
    );
    assert!(r.feasible);
    assert!(r.total_cost <= 500.0);
    assert!(
        r.by_line[&Line::G] >= 2
            && r.by_line[&Line::D] >= 6
            && r.by_line[&Line::M] >= 6
            && r.by_line[&Line::A] >= 4
    );
    assert!(r.players.iter().all(|p| p.s.available));
}

#[test]
fn tournoi_impose_et_exclu() {
    let pool = pool();
    let r = tournament(
        &pool,
        500.0,
        &["L1-esteban-lepaul".into()],
        &["L1-florian-thauvin".into()],
    );
    assert!(r.players.iter().any(|p| p.s.p.id == "L1-esteban-lepaul"));
    assert!(!r.players.iter().any(|p| p.s.p.id == "L1-florian-thauvin"));
}

#[test]
fn tournoi_infaisable() {
    assert!(!tournament(&pool(), 20.0, &[], &[]).feasible);
}

#[test]
fn encheres_prix_et_styles() {
    let pool = pool();
    let rules = SquadRules::default();
    let m = |style| Market {
        managers: 8,
        budget: 500.0,
        rules: &rules,
        style,
        history: &[],
    };
    let a = estimate_prices(&pool, &m(Style::Agressif));
    let p = estimate_prices(&pool, &m(Style::Prudent));
    assert!(pool.iter().all(|s| a[&s.p.id] >= s.p.cote));
    assert!(a["L1-florian-thauvin"] > p["L1-florian-thauvin"]);
}

#[test]
fn encheres_tour_2() {
    let pool = pool();
    let rules = SquadRules::default();
    let owned: Vec<Scored> = pool
        .iter()
        .filter(|s| ["L1-jeffrey-de-lange", "L1-amine-gouiri"].contains(&s.p.id.as_str()))
        .cloned()
        .collect();
    let m = Market {
        managers: 8,
        budget: 500.0,
        rules: &rules,
        style: Style::Equilibre,
        history: &[],
    };
    let t0 = Instant::now();
    let plan = plan_bids(&pool, &m, 400.0, &owned, &["L1-esteban-lepaul".into()]);
    let spent: f64 = plan.bids.iter().map(|b| b.bid).sum();
    println!(
        "{} mises, {} M€, réserve {}, {:?}",
        plan.bids.len(),
        spent,
        plan.reserve,
        t0.elapsed()
    );
    assert!(plan.feasible);
    assert_eq!(plan.needs[&Line::G], 1);
    assert_eq!(plan.needs[&Line::A], 3);
    assert!(spent <= 400.0);
    assert!(
        !plan
            .bids
            .iter()
            .any(|b| b.player.p.id == "L1-esteban-lepaul")
    );
}

#[test]
fn compo_onze_et_banc() {
    let pool = pool();
    let r = tournament(&pool, 500.0, &[], &[]);
    let squad: Vec<Scored> = r.players.into_iter().map(|p| p.s).collect();
    let l = best_formation(&squad);
    assert_eq!(l.xi.values().map(Vec::len).sum::<usize>(), 11);
    assert!(l.bench.iter().filter(|s| s.line == Line::G).count() <= 1);
    assert_eq!(l.bench.len(), 7);
    // banc : chaque ligne de champ couverte, rangé G, D, M, A
    for line in [Line::D, Line::M, Line::A] {
        assert!(l.bench.iter().any(|s| s.line == line), "pas de {line:?} au banc");
    }
    assert!(l.bench.windows(2).all(|w| w[0].line <= w[1].line));
    // capitaine : titulaire, jamais le gardien
    let cap = l.captain.as_ref().unwrap();
    assert!(!l.xi[&Line::G].iter().any(|s| &s.p.id == cap));
    assert!(l.xi.values().flatten().any(|s| &s.p.id == cap));
    // changements tactiques : 6 au plus, jamais le gardien, remplaçant du banc et du même poste
    assert!(!l.subs.is_empty() && l.subs.len() <= 6);
    for t in &l.subs {
        let b = l.bench.iter().find(|s| s.p.id == t.player_in).unwrap();
        let s = l.xi.values().flatten().find(|s| s.p.id == t.player_out).unwrap();
        assert!(b.line != Line::G && b.line == s.line);
        assert_eq!(t.below * 2.0, (t.below * 2.0).round());
    }
    // atouts classés, McDo+ jamais sur le capitaine
    assert!(l.bonuses.windows(2).all(|w| w[0].gain >= w[1].gain));
    let mcdo = l.bonuses.iter().find(|b| b.name == "McDo+").unwrap();
    assert_ne!(mcdo.target.as_ref(), Some(cap));
    assert_eq!(defense_bonus(3), 0.0);
    assert_eq!(defense_bonus(4), 0.5);
    assert_eq!(defense_bonus(5), 1.0);
    assert_eq!(
        best_lineup(&squad, "5-4-1", 7).unwrap().xi[&Line::D].len(),
        5
    );
}

#[test]
fn probas_coherentes() {
    let (h, d, a) = win_probabilities(
        TeamForm {
            ppg: 2.5,
            gdpg: 1.5,
        },
        TeamForm {
            ppg: 1.0,
            gdpg: -0.5,
        },
        0.35,
    );
    assert!(h > a && (h + d + a - 1.0).abs() < 0.02);
}

#[test]
fn export_mpgstats_csv() {
    let csv = "Joueur;Poste;Cote;Note;Buts;%Titu;Journées;Club;Indispo ?\n\
Estéban Lepaul;A;42;6.32/11(6.88/4){5.95/29};12{24};64%(75%){81%};7.5* 8** 7** (5†);REN;\n\
Tiago Santos;DL;1;5.83/6{5.05/19};2;43%{39%};3;LIL;Ligs. Croisés (5 sem.)\n\
Sans Poste;X;3;5;0;0%;;OM;\n";
    let r = ingest::load(csv.as_bytes(), "export.csv", League::L1).unwrap();
    assert_eq!(r.players.len(), 2);
    assert_eq!(r.skipped.len(), 1);
    let l = &r.players[0];
    assert_eq!(
        (
            l.avg_note,
            l.nb_notes,
            l.prev_avg_note,
            l.goals,
            l.titu_rate,
            l.cote
        ),
        (6.32, 11, Some(5.95), 12, 0.64, 42.0)
    );
    assert_eq!(l.id, "L1-esteban-lepaul");
    assert_eq!(l.last_notes.len(), 4);
    assert!(r.players[1].injury.as_deref().unwrap().contains("Croisés"));
    assert!(!availability(&r.players[1]).0);
}

#[test]
fn dates_bson_en_json() {
    let m = crate::db::MatchDoc {
        id: 1,
        league: League::L1,
        matchday: 15,
        utc_date: chrono::DateTime::from_timestamp(1_799_000_000, 0).unwrap(),
        status: "SCHEDULED".into(),
        home_club_id: 1,
        away_club_id: 2,
        home_name: "A".into(),
        away_name: "B".into(),
        home_goals: None,
        away_goals: None,
        odds: None,
    };
    // en BSON : vraie date ; en JSON d'API : chaîne ISO
    assert!(matches!(
        bson::to_document(&m).unwrap().get("utcDate"),
        Some(bson::Bson::DateTime(_))
    ));
    let j = crate::routes::iso_for_test(&m);
    assert!(
        j["utcDate"].as_str().unwrap().starts_with("2027-01-03"),
        "{j}"
    );
}

#[test]
fn export_mpgstats_xlsx() {
    let bytes = std::fs::read("tests-data/export-mpgstats.xlsx").unwrap();
    let r = ingest::load(&bytes, "export.xlsx", League::L1).unwrap();
    let v = &r.players[0];
    assert_eq!(
        (
            v.name.as_str(),
            v.club.as_str(),
            v.cote,
            v.avg_note,
            v.nb_notes,
            v.titu_rate
        ),
        ("Vitinha", "PSG", 24.0, 6.13, 12, 0.71)
    );
}

#[test]
fn effectif_valide_et_refuse() {
    use crate::routes::check_squad;
    assert!(check_squad("abc-1", "Tournoi", &["L1-x".into()]).is_ok());
    assert!(check_squad("a b", "Tournoi", &[]).is_err()); // id invalide
    assert!(check_squad("abc", "   ", &[]).is_err()); // nom vide
    assert!(check_squad("abc", "ok", &vec!["x".to_string(); 81]).is_err()); // trop grand
}

/// Extrait au format de backend.mpgstats.fr (clés abrégées), deux clubs au même code.
const MPGSTATS: &str = r#"{
  "mL": {"aS": {"i": 55, "c": [1, 2, 3], "cD": {"d": 14}}},
  "c": [
    {"i": 1, "n": "Rennes", "a": "REN", "s": {"pl": 14, "p": 30, "GA": 12, "GS": 25}},
    {"i": 2, "n": "Brest", "a": "BRE", "s": {"pl": 14, "p": 30, "GA": 3, "GS": 20}},
    {"i": 3, "n": "Brentford", "a": "BRE", "s": {"pl": 14, "p": 10, "GA": -9, "GS": 11}}
  ],
  "e": [
    {"i": 99, "d": 13, "s": 55, "dB": 1796000000, "t1": 3, "t2": 1, "t1s": 0, "t2s": 3},
    {"i": 100, "d": 14, "s": 55, "dB": 1797000000, "t1": 1, "t2": 2, "t1s": 2, "t2s": 0},
    {"i": 101, "d": 15, "s": 55, "dB": 1799000000, "t1": 2, "t2": 1, "o": {"hc": 0.3, "dc": 0.25, "ac": 0.45}},
    {"i": 90, "d": 15, "s": 51, "dB": 1700000000, "t1": 2, "t2": 1, "t1s": 1, "t2s": 1}
  ],
  "p": [
    {"n": "Lepaul", "f": "Estéban", "fp": "A", "c": 1, "r": 42,
     "s": {"a": 6.32, "n": 11, "g": 12, "tn": 0.64, "Oa": 5.95, "On": 29},
     "p": [{"n": 5, "e": 100, "D": 14, "s": 1}, {"e": 101, "D": 15}, {"n": 8, "e": 99, "D": 13, "g": 2}, {"n": 7, "e": 90, "D": 15}],
     "fo": [{"t": "I", "d": "Ischio", "dE": 1800000000, "e": 101}, {"t": "S", "e": 100}],
     "a": {"a": 61.5}},
    {"n": "Sans cote", "fp": "G", "c": 2},
    {"n": "Doué", "f": "Désiré", "fp": "MO", "c": 2, "r": 30, "fo": [{"t": "I", "d": "En reprise", "e": 101}]}
  ]
}"#;

#[test]
fn mpgstats_json() {
    let now = chrono::DateTime::from_timestamp(1_798_000_000, 0).unwrap();
    let d = crate::mpgstats::parse(MPGSTATS.as_bytes(), League::L1, now).unwrap();
    assert_eq!(d.players.len(), 2, "le joueur sans cote est ignoré");
    let p = &d.players[0];
    assert_eq!(p.id, "L1-esteban-lepaul", "mêmes ids que l'import fichier");
    assert_eq!((p.club.as_str(), p.position, p.cote), ("REN", Position::A, 42.0));
    assert_eq!((p.avg_note, p.nb_notes, p.goals, p.titu_rate), (6.32, 11, 12, 0.64));
    // saison passée recalculée depuis les matchs (Oa/On cumulent les deux saisons)
    assert_eq!((p.prev_avg_note, p.prev_nb_notes), (Some(7.0), 1));
    assert_eq!(p.last_notes, ["(5)", "8**"], "saison en cours seulement, la plus récente d'abord");
    assert_eq!(p.injury.as_deref(), Some("Ischio (4 sem.)"), "seule l'absence du prochain match compte");
    assert!(!availability(p).0);
    assert_eq!(p.auction_avg, Some(61.5));
    // codes uniques dans le championnat, et incertain = disponible à moitié
    assert_eq!(d.players[1].club, "BRE");
    assert_eq!(availability(&d.players[1]), (true, 0.8));
    // classement : à points égaux, la différence de buts départage
    let order: Vec<&str> = d.teams.iter().map(|t| t.mpg_code.as_str()).collect();
    assert_eq!(order, ["REN", "BRE", "BRE2"]);
    assert_eq!(d.teams[0].position, 1);
    // calendrier : saison en cours seulement, cotes des bookmakers gardées
    assert_eq!(d.matches.len(), 3);
    assert_eq!(d.matches[0].status, "FINISHED");
    assert_eq!(d.matches[2].odds, Some([0.3, 0.25, 0.45]));
}

#[test]
fn encheres_prix_reels_mpg() {
    let mut pool = pool();
    let rules = SquadRules::default();
    let m = Market { managers: 8, budget: 500.0, rules: &rules, style: Style::Equilibre, history: &[] };
    let id = "L1-florian-thauvin";
    let before = estimate_prices(&pool, &m)[id];
    let s = pool.iter_mut().find(|s| s.p.id == id).unwrap();
    s.p.auction_avg = Some(s.p.cote * 3.0);
    let after = estimate_prices(&pool, &m)[id];
    assert!(after > before, "un joueur payé cher sur MPG doit coûter plus : {before} -> {after}");
}

/// Backtest de l'indice sur les JSON bruts MPG Stats (un fichier par championnat) :
/// BACKTEST_DIR=/chemin cargo test --release backtest -- --ignored --nocapture
#[test]
#[ignore]
fn backtest() {
    use crate::mpgstats::{Sample, backtest_samples};
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    let files = [
        ("Ligue-1", League::L1),
        ("Premier-League", League::PL),
        ("Liga", League::LIGA),
        ("Serie-A", League::SA),
    ];
    let mut all: Vec<Sample> = vec![];
    let mut per_league = vec![];
    for (f, l) in files {
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        let s = backtest_samples(&bytes, l, 5).unwrap();
        per_league.push((f, s.len()));
        println!("{f} : {} échantillons", s.len());
        all.extend(s);
    }
    assert!(!all.is_empty());
    let played: Vec<&Sample> = all.iter().filter(|s| s.note.is_some()).collect();
    let mae = |f: &dyn Fn(&Sample) -> f64| {
        played.iter().map(|s| (f(s) - s.note.unwrap()).abs()).sum::<f64>() / played.len() as f64
    };
    let brier = |f: &dyn Fn(&Sample) -> f64| {
        all.iter()
            .map(|s| (f(s) - if s.note.is_some() { 1.0 } else { 0.0 }).powi(2))
            .sum::<f64>()
            / all.len() as f64
    };
    let corr = |f: &dyn Fn(&Sample) -> f64| {
        let xs: Vec<(f64, f64)> = played.iter().map(|s| (f(s), s.note.unwrap())).collect();
        let n = xs.len() as f64;
        let (mx, my) = (xs.iter().map(|p| p.0).sum::<f64>() / n, xs.iter().map(|p| p.1).sum::<f64>() / n);
        let cov: f64 = xs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let vx: f64 = xs.iter().map(|p| (p.0 - mx).powi(2)).sum();
        let vy: f64 = xs.iter().map(|p| (p.1 - my).powi(2)).sum();
        cov / (vx * vy).sqrt()
    };
    let index = |w: Weights| move |s: &Sample| score(s.stats.clone(), s.fx, &w).next_index;
    let mean = played.iter().map(|s| s.note.unwrap()).sum::<f64>() / played.len() as f64;
    println!("\n{} notes à prédire, moyenne réelle {mean:.2}", played.len());
    println!("Erreur moyenne (MAE) sur la note :");
    println!("  constante {mean:.2}          {:.3}", mae(&|_| mean));
    println!("  moyenne saison brute     {:.3}", mae(&|s| if s.stats.nb_notes > 0 { s.stats.avg_note } else { 5.0 }));
    println!("  indice actuel            {:.3}", mae(&index(DEFAULT_WEIGHTS)));
    println!("Corrélation avec la note (plus haut = mieux classe les joueurs) :");
    println!("  moyenne saison brute     {:.3}", corr(&|s| if s.stats.nb_notes > 0 { s.stats.avg_note } else { 5.0 }));
    println!("  indice actuel            {:.3}", corr(&index(DEFAULT_WEIGHTS)));
    println!("Brier sur « a joué » (plus bas = mieux) :");
    println!("  taux de titularisation   {:.4}", brier(&|s| s.stats.titu_rate));
    println!("  taux de participation    {:.4}", brier(&|s| s.stats.play_rate));
    let last5 = |s: &Sample| s.stats.last_notes.len() as f64 / 5.0;
    println!("  participation 5 dernières {:.4}", brier(&last5));
    for k in [0.3, 0.5, 0.7] {
        println!("  mélange {k} × 5 dernières  {:.4}", brier(&|s| k * last5(s) + (1.0 - k) * s.stats.play_rate));
    }
    println!("  play_prob de l'app       {:.4}", brier(&|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS).play_prob));

    // absences : probabilité prédite contre part réelle de joueurs qui ont joué
    let mut by: std::collections::BTreeMap<String, (f64, f64, u32)> = Default::default();
    for s in &all {
        let Some(inj) = &s.stats.injury else { continue };
        let key = inj.split(" (").next().unwrap_or(inj).to_string();
        let key = if inj.contains("sem.") && !inj.starts_with("Hors") { format!("blessure ({key})") } else { key };
        let e = by.entry(key).or_default();
        e.0 += availability(&s.stats).1;
        e.1 += if s.note.is_some() { 1.0 } else { 0.0 };
        e.2 += 1;
    }
    let mut rows: Vec<_> = by.into_iter().filter(|(_, v)| v.2 >= 15).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.2));
    println!("Absences annoncées (facteur de l'app → part réelle ayant joué) :");
    for (k, (f, j, n)) in rows {
        println!("  {k:<40} {n:>5}  {:.2} → {:.2}", f / n as f64, j / n as f64);
    }

    let mut best = (f64::MAX, DEFAULT_WEIGHTS);
    for r in [0.0, 0.1, 0.2, 0.3] {
        for fixture in [0.0, 0.5, 1.0] {
            for k in [0.5, 1.0, 1.5, 2.0, 3.0] {
                for prior in [2.0, 4.0, 8.0, 12.0, 16.0, 24.0] {
                    let w = Weights {
                        season: 1.0 - r,
                        recent: r,
                        fixture,
                        prev_season_weight: k,
                        prev_season_prior: prior,
                        ..DEFAULT_WEIGHTS
                    };
                    let e = -corr(&index(w));
                    if e < best.0 {
                        best = (e, w);
                    }
                }
            }
        }
    }
    println!("Meilleurs poids : corrélation {:.3}, MAE {:.3} avec {:?}", -best.0, mae(&index(best.1)), best.1);
    let w = best.1;
    for (label, w2) in [
        ("sans forme récente", Weights { season: 1.0, recent: 0.0, ..w }),
        ("forme à 0,4", Weights { season: 0.6, recent: 0.4, ..w }),
        ("sans contexte de match", Weights { fixture: 0.0, ..w }),
        ("sans saison passée", Weights { prev_season_weight: 0.0, ..w }),
        ("saison passée à poids 1", Weights { prev_season_weight: 1.0, ..w }),
        ("sans note neutre", Weights { prev_season_prior: 0.0, ..w }),
    ] {
        println!("  {label:<24} corrélation {:.3}", corr(&index(w2)));
    }
    // contexte de match par ligne : coefficient qui maximise la corrélation dans la ligne
    let no_fx = Weights { fixture: 0.0, ..w };
    for line in Line::ALL {
        let part: Vec<&Sample> = played.iter().copied().filter(|s| s.stats.position.line() == line).collect();
        let c = |k: f64| {
            let xs: Vec<(f64, f64)> = part
                .iter()
                .map(|s| {
                    let wp = s.fx.map_or(0.35, |f| f.win_prob);
                    (score(s.stats.clone(), s.fx, &no_fx).next_index + (wp - 0.35) * k, s.note.unwrap())
                })
                .collect();
            let m = xs.len() as f64;
            let (mx, my) = (xs.iter().map(|p| p.0).sum::<f64>() / m, xs.iter().map(|p| p.1).sum::<f64>() / m);
            let cov: f64 = xs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
            cov / (xs.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>() * xs.iter().map(|p| (p.1 - my).powi(2)).sum::<f64>()).sqrt()
        };
        let ks = [-0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0];
        let err = |k: f64| {
            part.iter()
                .map(|s| {
                    let wp = s.fx.map_or(0.35, |f| f.win_prob);
                    (score(s.stats.clone(), s.fx, &no_fx).next_index + (wp - 0.35) * k - s.note.unwrap()).powi(2)
                })
                .sum::<f64>()
                / part.len() as f64
        };
        let best_c = ks.iter().copied().max_by(|a, b| c(*a).total_cmp(&c(*b))).unwrap();
        let best_e = ks.iter().copied().min_by(|a, b| err(*a).total_cmp(&err(*b))).unwrap();
        println!(
            "  contexte {line:?} : k corrélation = {best_c}, k MSE = {best_e} (MSE {:.3}, à 0,5 : {:.3}, à 0 : {:.3})",
            err(best_e), err(0.5), err(0.0)
        );
    }
    // même gain dans chaque championnat ? (corrélation actuelle -> meilleure)
    let mut start = 0;
    for (f, n) in per_league {
        let part: Vec<&Sample> = all[start..start + n].iter().filter(|s| s.note.is_some()).collect();
        start += n;
        let c = |g: &dyn Fn(&Sample) -> f64| {
            let xs: Vec<(f64, f64)> = part.iter().map(|s| (g(s), s.note.unwrap())).collect();
            let m = xs.len() as f64;
            let (mx, my) = (xs.iter().map(|p| p.0).sum::<f64>() / m, xs.iter().map(|p| p.1).sum::<f64>() / m);
            let cov: f64 = xs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
            cov / (xs.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>() * xs.iter().map(|p| (p.1 - my).powi(2)).sum::<f64>()).sqrt()
        };
        println!("  {f:<16} {:.3} -> {:.3}", c(&index(DEFAULT_WEIGHTS)), c(&index(w)));
    }
}
