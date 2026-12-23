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
        bench_weight: [1.0, 1.0],
        cost_bonus: 0.0005,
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
        rivals: &[],
        knapsack: PLAN_KNAPSACK,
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
        rivals: &[],
        knapsack: PLAN_KNAPSACK,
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
    // minimum légal + 1 D et 1 M de remplaçants : 1 G et 1 A déjà achetés, 18 à prendre
    assert_eq!((plan.needs[&Line::D], plan.needs[&Line::M]), (7, 7));
    assert_eq!(plan.bids.len(), 18);
    assert!(spent <= 400.0);
    assert!(
        !plan
            .bids
            .iter()
            .any(|b| b.player.p.id == "L1-esteban-lepaul")
    );
    // ligue limitée à 18 joueurs : pas de remplaçants en plus, 16 à prendre
    let r18 = SquadRules { size_max: 18, ..SquadRules::default() };
    let plan = plan_bids(&pool, &Market { rules: &r18, ..m }, 400.0, &owned, &[]);
    assert_eq!((plan.needs[&Line::D], plan.needs[&Line::M], plan.bids.len()), (6, 6, 16));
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
     "a": {"a": 61.5, "n": 400, "m": 42, "M": 140, "D1a": 44, "Q1a": 50, "Q2a": 60, "Q3a": 72, "D9a": 90, "BR1": 80,
           "n6": 200, "m6": 42, "M6": 120, "Q16": 48, "Q26": 57, "Q36": 68, "D96": 84, "BR16": 75,
           "n8": 120, "Q28": 62, "Q38": 75, "n10": 9, "Q210": 70, "Q310": 80, "f": "2026-12-06"}},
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
    // lois de prix par taille : toutes, 6, 8 ; pas 10 (moins de 20 achats)
    let law = p.auction.unwrap();
    assert_eq!(law[0].unwrap().q, [42.0, 44.0, 50.0, 60.0, 72.0, 90.0, 140.0]);
    let l6 = law[1].unwrap();
    assert_eq!((l6.n, l6.q[3], l6.q[4], l6.br1), (200, 57.0, 68.0, 0.75));
    assert!(l6.q[1] >= l6.q[0] && l6.q[1] <= l6.q[2], "10e centile reconstruit entre min et Q1");
    assert!(law[2].is_some() && law[3].is_none());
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
    let m = Market { managers: 8, budget: 500.0, rules: &rules, style: Style::Equilibre, history: &[], rivals: &[], knapsack: PLAN_KNAPSACK };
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

/// Moteur de match : l'exemple du défenseur noté 8 de REGLES §5.2, l'arrêt MPG (§5.3),
/// les Rotaldos et leurs CSC (§4.1).
#[test]
fn match_mpg() {
    use crate::sim::*;
    let slot = |line, note| Slot { line, note, goals: 0, csc: 0, rotaldo: false, def_bonus: 0.0 };
    let team = |g: f64, d: f64, m: f64, a: f64| {
        let mut v = vec![slot(Line::G, g)];
        v.extend([slot(Line::D, d); 4]);
        v.extend([slot(Line::M, m); 4]);
        v.extend([slot(Line::A, a); 2]);
        v
    };
    // un défenseur à 8 passe l'attaque (< 8), le milieu (< 7), la défense (< 6,5), puis le gardien (< 6)
    let mut att = team(5.0, 4.0, 4.0, 4.0);
    att[1].note = 8.0;
    assert_eq!(goals(&att, &team(5.5, 6.0, 6.5, 7.5), false), 1);
    assert_eq!(goals(&att, &team(6.0, 6.0, 6.5, 7.5), false), 0, "égalité avec le gardien, à l'extérieur");
    assert_eq!(goals(&att, &team(6.0, 6.0, 6.5, 7.5), true), 1, "égalité, l'attaque gagne");
    // arrêt MPG : un seul but réel annulé
    let mut att = team(5.0, 4.0, 4.0, 4.0);
    att[9].goals = 2;
    assert_eq!(goals(&att, &team(8.0, 6.0, 6.0, 6.0), true), 1);
    // compo : titulaire absent, remplacé au même poste ; sinon par un D à −1 ; sinon Rotaldo
    let ids = |v: &[(Line, &str)]| v.iter().map(|(l, s)| (*l, s.to_string())).collect::<Vec<_>>();
    let c = Compo {
        xi: ids(&[(Line::G, "g"), (Line::D, "d1"), (Line::M, "m1"), (Line::M, "m2"), (Line::A, "a1")]),
        bench: ids(&[(Line::D, "d2"), (Line::M, "m3")]),
        captain: Some("d1".into()),
        subs: vec![("m3".into(), "m1".into(), 5.0)],
        def_bonus: 0.5,
        atout: None,
    };
    let perf = |id: &str| match id {
        "g" | "d1" => Some(Played { note: 6.0, goals: 0, csc: 0 }),
        "m1" => Some(Played { note: 4.5, goals: 1, csc: 0 }),
        "m3" | "d2" => Some(Played { note: 5.0, goals: 0, csc: 0 }),
        _ => None,
    };
    let f = resolve(&c, &perf);
    let notes: Vec<f64> = f.iter().map(|s| s.note).collect();
    // d1 : 6 + 0,5 défense + 0,5 capitaine ; m1 sort (4,5 < 5), son but ne compte plus ; m2 absent → d2 à −1 ; a1 → Rotaldo
    assert_eq!(notes, vec![6.0, 7.0, 5.0, 4.0, 2.5]);
    assert_eq!(f.iter().map(|s| s.goals).sum::<u32>(), 0);
    assert!(f[4].rotaldo);
    let mut rot = team(5.0, 5.0, 5.0, 5.0);
    for s in &mut rot[..7] {
        s.rotaldo = true;
    }
    assert_eq!(goals(&team(1.0, 1.0, 1.0, 1.0), &rot, true), 2, "7 Rotaldos = 2 CSC");
    // Tournoi (§10) : 0-0, départage à la moyenne des 11 sans bonus défense
    let a = team(5.0, 5.0, 5.0, 5.0);
    let mut b = team(5.0, 4.5, 5.0, 5.0);
    for s in &mut b[1..5] {
        (s.note, s.def_bonus) = (s.note + 1.0, 1.0);
    }
    assert_eq!(result(&a, &b, false, Mode::Ligue), 1.0);
    assert_eq!(result(&a, &b, false, Mode::Tournoi), 1.0, "la défense à 4,5 + 1 de bonus compte 4,5 au départage");
    assert_eq!(result(&a, &a, true, Mode::Tournoi), 0.5, "égalité parfaite : tirage au sort");
}

/// Matchs MPG entiers rejoués sur les journées passées (TODO §1), entre effectifs tirés au hasard :
/// BACKTEST_DIR=/chemin cargo test --release simulation -- --ignored --nocapture
#[test]
#[ignore]
fn simulation() {
    use crate::mpgstats::{Sample, backtest_samples};
    use crate::sim::*;
    use std::collections::HashMap;
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ std::env::var("SEED").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let compo = |l: Lineup, shift: Option<f64>, captain: bool| Compo {
        xi: Line::ALL.iter().flat_map(|ln| l.xi[ln].iter().map(move |s| (*ln, s.p.id.clone()))).collect(),
        bench: l.bench.iter().map(|s| (s.line, s.p.id.clone())).collect(),
        captain: if captain { l.captain.clone() } else { None },
        subs: shift.map_or(vec![], |k| {
            l.subs.iter().map(|t| (t.player_in.clone(), t.player_out.clone(), t.below + k)).collect()
        }),
        def_bonus: defense_bonus(l.xi[&Line::D].len() as u32),
        atout: None,
    };
    // pénalité de risque de lineup_score (2,2) remplacée par `risk`
    let app = move |risk: f64, shift: Option<f64>, captain: bool| {
        move |team: &[&Sample]| {
            let squad: Vec<Scored> = team
                .iter()
                .map(|s| {
                    let mut x = score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS);
                    x.next_index -= (1.0 - x.play_prob) * (risk - 2.2);
                    x
                })
                .collect();
            compo(best_formation(&squad), shift, captain)
        }
    };
    // manager « naïf » : moyenne de la saison, sans regarder les absences ni programmer de changement
    let naive = move |team: &[&Sample]| {
        let squad: Vec<Scored> = team
            .iter()
            .map(|s| {
                let mut x = score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS);
                x.next_index = if s.stats.nb_notes > 0 { s.stats.avg_note } else { 5.0 };
                (x.play_prob, x.available) = (1.0, true);
                x
            })
            .collect();
        compo(best_formation(&squad), None, true)
    };
    // SIM_MODE=tournoi : matchs à élimination (§10), points = qualifications
    let mode = if std::env::var("SIM_MODE").is_ok_and(|m| m == "tournoi") { Mode::Tournoi } else { Mode::Ligue };
    let by_sim = move |m: Mode| {
        move |team: &[&Sample]| {
            let squad: Vec<Scored> = team.iter().map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
            best_formation_sim(&squad, 400, m).compo()
        }
    };
    // la compo de référence, plus un atout (McDo+ sur la cible conseillée par l'app)
    // gain prévu de l'atout conseillé, dans l'ordre des appels (équipe 0 à 9 de chaque journée)
    let pred = std::rc::Rc::new(std::cell::RefCell::new(Vec::<f64>::new()));
    let pred_in = pred.clone();
    let with_atout = move |a: &'static str| {
        let pred = pred_in.clone();
        move |team: &[&Sample]| {
            let squad: Vec<Scored> = team.iter().map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
            let mut l = best_formation(&squad);
            // la cible de McDo+ vient aussi de rank_bonuses
            if a == "conseillé" || a == "McDo+" {
                rank_bonuses(&mut l, &squad, 400, &[]);
            }
            let mcdo = l.bonuses.iter().find(|b| b.name == "McDo+").and_then(|b| b.target.clone());
            if a == "conseillé" {
                pred.borrow_mut().push(l.bonuses[0].gain);
            }
            let a = if a == "conseillé" { l.bonuses[0].name } else { a };
            let mut c = compo(l, Some(0.0), true);
            c.atout = match a {
                "Cheat code 18-26" => Some(Atout::Cheat),
                "Zahia" => Some(Atout::Zahia),
                "Suarez" => Some(Atout::Suarez),
                "Cheat" => Some(Atout::Cheat),
                _ => mcdo.map(Atout::McDo),
            };
            c
        }
    };
    let mut variants: Vec<(&str, Box<dyn Fn(&[&Sample]) -> Compo>)> = vec![
        ("dispositif par somme (référence)", Box::new(app(2.2, Some(0.0), true))),
        ("dispositif par simulation, ligue", Box::new(by_sim(Mode::Ligue))),
        ("dispositif par simulation, tournoi", Box::new(by_sim(Mode::Tournoi))),
        ("sans changements tactiques", Box::new(app(2.2, None, true))),
        ("seuils −1", Box::new(app(2.2, Some(-1.0), true))),
        ("seuils −0,5", Box::new(app(2.2, Some(-0.5), true))),
        ("seuils +0,5", Box::new(app(2.2, Some(0.5), true))),
        ("risque 1", Box::new(app(1.0, Some(0.0), true))),
        ("risque 3,5", Box::new(app(3.5, Some(0.0), true))),
        ("sans capitaine", Box::new(app(2.2, Some(0.0), false))),
        ("naïf (moyenne saison)", Box::new(naive)),
        ("atout Zahia", Box::new(with_atout("Zahia"))),
        ("atout McDo+ (cible par simulation)", Box::new(with_atout("McDo+"))),
        ("atout Suarez", Box::new(with_atout("Suarez"))),
        ("atout Cheat code", Box::new(with_atout("Cheat"))),
        ("atout conseillé (rank_bonuses)", Box::new(with_atout("conseillé"))),
    ];
    // ATOUTS=1 : la référence et les atouts seulement (REGLES §7)
    if std::env::var("ATOUTS").is_ok() {
        variants.retain(|(n, _)| n.contains("référence") || n.starts_with("atout"));
    }
    // WAVE_SPEC : une variante par ligne, "nom|season|recent|fixture|prior|prevw|kD|kM|kA|risque|seuils"
    // (kX = poids du taux de buts dans l'indice, par ligne ; la première ligne sert de référence)
    if let Ok(spec) = std::env::var("WAVE_SPEC") {
        variants.clear();
        for line in spec.lines().filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.split('|').collect();
            let n = |i: usize| f[i].trim().parse::<f64>().unwrap();
            let w = Weights { season: n(1), recent: n(2), fixture: n(3), prev_season_prior: n(4), prev_season_weight: n(5), goal_index: [0.0; 4], ..DEFAULT_WEIGHTS };
            let (kd, km, ka, risk, shift) = (n(6), n(7), n(8), n(9), n(10));
            let gp: f64 = std::env::var("GOAL_PRIOR").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let name: &'static str = Box::leak(f[0].trim().to_string().into_boxed_str());
            let v = move |team: &[&Sample]| {
                let squad: Vec<Scored> = team
                    .iter()
                    .map(|s| {
                        let mut x = score(s.stats.clone(), s.fx, &w);
                        let gr = s.stats.goals as f64 / (s.stats.nb_notes as f64 + gp).max(1.0);
                        x.next_index += gr * match x.line { Line::D => kd, Line::M => km, Line::A => ka, Line::G => 0.0 };
                        x.next_index -= (1.0 - x.play_prob) * (risk - 2.2);
                        x
                    })
                    .collect();
                compo(best_formation(&squad), Some(shift), true)
            };
            variants.push((name, Box::new(v)));
        }
    }

    if mode == Mode::Tournoi {
        // les variantes par simulation sont lentes : en tournoi on ne garde que les réglages rapides
        variants.retain(|(n, _)| !n.contains("simulation") && !n.starts_with("naïf"));
    }
    const TEAMS: usize = 10;
    const DRAFTS: usize = 30;
    // [variante] -> (points, victoires, nuls, écarts de points à la référence, buts)
    let mut acc = vec![(0.0, 0u32, 0u32, Vec::<f64>::new(), 0u32); variants.len()];
    let mut rotaldos = (0u32, 0u32);
    let adv = variants.iter().position(|(n, _)| n.starts_with("atout conseillé"));
    // ATOUTS : par stock/journées, (premières journées, meilleures prévues, meilleures après coup, au hasard) en points
    let ratios = [0.2, 0.33, 0.5];
    let mut stock_acc = vec![[0.0f64; 5]; ratios.len()];
    // dispositif contre l'adversaire type / contre sa compo : écarts de points à la référence
    let mut formation_vs: [Vec<f64>; 2] = [vec![], vec![]];
    let mut seasons = 0usize;
    // par équipe et par journée : (prévu type, réel type, prévu contre l'adversaire, réel, Zahia, meilleur après coup)
    let mut pred_all: Vec<[f64; 6]> = vec![];
    // variante de chaque atout, dans l'ordre des noms de `rank_bonuses`
    let kinds: Vec<(&str, usize)> = [("Zahia", "atout Zahia"), ("McDo+", "atout McDo+"), ("Suarez", "atout Suarez"), ("Cheat code 18-26", "atout Cheat code")]
        .iter()
        .filter_map(|(b, v)| Some((*b, variants.iter().position(|(n, _)| n == v)?)))
        .collect();
    for (f, l) in [("Ligue-1", League::L1), ("Premier-League", League::PL), ("Liga", League::LIGA), ("Serie-A", League::SA)] {
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        let first = 5;
        let all = backtest_samples(&bytes, l, first).unwrap();
        let last = all.iter().map(|s| s.day).max().unwrap();
        let by: HashMap<(&str, i64), &Sample> = all.iter().map(|s| ((s.stats.id.as_str(), s.day), s)).collect();
        let pool: Vec<&Sample> = all.iter().filter(|s| s.day == first).collect();
        for _ in 0..DRAFTS {
            // par équipe : (gain prévu, gain réel) de l'atout conseillé à chaque journée
            let mut season: Vec<Vec<[f64; 6]>> = vec![vec![]; TEAMS];
            // mercato : chaque ligne tirée par cote bruitée, distribuée en serpentin, 2 G 7 D 7 M 4 A
            let mut squads: Vec<Vec<&str>> = vec![vec![]; TEAMS];
            for (line, n) in [(Line::G, 2), (Line::D, 7), (Line::M, 7), (Line::A, 4)] {
                let mut p: Vec<(f64, &str)> = pool
                    .iter()
                    .filter(|s| s.stats.position.line() == line)
                    .map(|s| (s.stats.cote * (0.5 + rnd()), s.stats.id.as_str()))
                    .collect();
                p.sort_by(|a, b| b.0.total_cmp(&a.0));
                for (i, (_, id)) in p.iter().take(n * TEAMS).enumerate() {
                    let r = i / TEAMS;
                    squads[if r % 2 == 0 { i % TEAMS } else { TEAMS - 1 - i % TEAMS }].push(id);
                }
            }
            for day in first..=last {
                let perf = |id: &str| {
                    let s = by.get(&(id, day))?;
                    Some(Played { note: s.note?, goals: s.goals, csc: s.csc })
                };
                let finals: Vec<Vec<(Vec<Slot>, Option<Atout>)>> = variants
                    .iter()
                    .map(|(_, v)| {
                        squads
                            .iter()
                            .map(|sq| {
                                let team: Vec<&Sample> = sq.iter().filter_map(|id| by.get(&(*id, day)).copied()).collect();
                                let c = v(&team);
                                (resolve(&c, &perf), c.atout)
                            })
                            .collect()
                    })
                    .collect();
                let day_pred: Vec<f64> = pred.borrow_mut().drain(..).collect();
                let mut day_real = vec![[0.0; 6]; TEAMS];
                // effectif et compo de référence de chaque équipe : l'adversaire du jour est connu
                let lu: Vec<(Vec<Scored>, Lineup)> = if adv.is_some() {
                    squads
                        .iter()
                        .map(|sq| {
                            let sc: Vec<Scored> = sq.iter().filter_map(|id| by.get(&(*id, day))).map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
                            let l = best_formation(&sc);
                            (sc, l)
                        })
                        .collect()
                } else {
                    vec![]
                };
                for (t, _) in &finals[0] {
                    rotaldos.0 += t.iter().filter(|s| s.rotaldo).count() as u32;
                    rotaldos.1 += 1;
                }
                // journée r du tournoi toutes rondes : méthode du cercle
                let r = (day - first) as usize;
                let mut order: Vec<usize> = (1..TEAMS).collect();
                order.rotate_left(r % (TEAMS - 1));
                order.insert(0, 0);
                for i in 0..TEAMS / 2 {
                    let (h, a) = if r % 2 == 0 { (order[i], order[TEAMS - 1 - i]) } else { (order[TEAMS - 1 - i], order[i]) };
                    // chaque variante joue contre la référence, à domicile puis à l'extérieur : (points, buts)
                    let res = |v: usize| {
                        // l'atout de la variante touche aussi la compo finale adverse (Suarez, Cheat code)
                        let ((hv, ah), mut ar) = (&finals[v][h], finals[0][a].0.clone());
                        let (mut hr, (av, aa)) = (finals[0][h].0.clone(), &finals[v][a]);
                        strike(&mut ar, ah.as_ref());
                        strike(&mut hr, aa.as_ref());
                        let (ar, hr) = (&ar, &hr);
                        let tie = |home: bool| mode == Mode::Tournoi || home;
                        [
                            (result(hv, ar, true, mode), goals(hv, ar, tie(true))),
                            (result(av, hr, false, mode), goals(av, hr, tie(false))),
                        ]
                    };
                    let win = if mode == Mode::Ligue { 3.0 } else { 1.0 };
                    let base = res(0);
                    if let Some(k) = adv {
                        let r = res(k);
                        let real: Vec<(&str, [f64; 2])> = kinds.iter().map(|(b, v)| {
                            let x = res(*v);
                            (*b, [x[0].0 - base[0].0, x[1].0 - base[1].0])
                        }).collect();
                        for (side, me, opp) in [(0, h, a), (1, a, h)] {
                            let opp_xi: Vec<Scored> = lu[opp].1.xi.values().flatten().cloned().collect();
                            let mut l = lu[me].1.clone();
                            rank_bonuses(&mut l, &lu[me].0, 400, &opp_xi);
                            let pick = real.iter().find(|(b, _)| *b == l.bonuses[0].name).map_or(0.0, |x| x.1[side]);
                            let best = real.iter().map(|x| x.1[side]).fold(f64::MIN, f64::max);
                            day_real[me] = [0.0, r[side].0 - base[side].0, l.bonuses[0].gain, pick, real[0].1[side], best];
                            // notre dispositif choisi contre l'adversaire type, puis contre sa compo, sans atout
                            for (j, lx) in [best_formation_sim(&lu[me].0, 400, Mode::Ligue), best_formation_vs(&lu[me].0, 400, Mode::Ligue, &opp_xi)].iter().enumerate() {
                                let mine = resolve(&lx.compo(), &perf);
                                formation_vs[j].push(result(&mine, &finals[0][opp].0, side == 0, mode) - base[side].0);
                            }
                        }
                    }
                    for (v, e) in acc.iter_mut().enumerate() {
                        for ((p, gf), (b, _)) in res(v).into_iter().zip(base) {
                            e.0 += p;
                            e.1 += (p == win) as u32;
                            e.2 += (mode == Mode::Ligue && p == 1.0) as u32;
                            e.3.push(p - b);
                            e.4 += gf;
                        }
                    }
                }
                if adv.is_some() && day_pred.len() == TEAMS {
                    for t in 0..TEAMS {
                        day_real[t][0] = day_pred[t];
                        season[t].push(day_real[t]);
                    }
                }
            }
            // stock limité : S atouts pour R journées, joués de 4 façons
            for seq in season.iter().filter(|q| !q.is_empty()) {
                seasons += 1;
                pred_all.extend(seq);
                for (i, ratio) in ratios.iter().enumerate() {
                    let k = ((seq.len() as f64 * ratio).round() as usize).max(1);
                    // les k journées au plus grand `by`, en comptant le gain réel `real`
                    let top = |by: usize, real: usize| {
                        let mut v = seq.clone();
                        v.sort_by(|x, y| y[by].total_cmp(&x[by]));
                        v.iter().take(k).map(|x| x[real]).sum::<f64>()
                    };
                    let s = &mut stock_acc[i];
                    s[0] += seq.iter().take(k).map(|x| x[1]).sum::<f64>();
                    s[1] += top(0, 1);
                    s[2] += top(2, 3);
                    s[3] += top(5, 5);
                    s[4] += seq.iter().take(k).map(|x| x[3]).sum::<f64>();
                }
            }
        }
    }
    if adv.is_some() && seasons > 0 {
        let n = pred_all.len() as f64;
        let mean = |i: usize| pred_all.iter().map(|x| x[i]).sum::<f64>() / n;
        let sd = |i: usize| (pred_all.iter().map(|x| (x[i] - mean(i)).powi(2)).sum::<f64>() / n).sqrt();
        let corr = |p: usize, r: usize| pred_all.iter().map(|x| (x[p] - mean(p)) * (x[r] - mean(r))).sum::<f64>() / n / (sd(p) * sd(r));
        println!("gain réel par match de l'atout joué : toujours Zahia {:.3}, conseillé contre l'adversaire type {:.3}, contre l'adversaire réel {:.3}, meilleur après coup {:.3}", mean(4), mean(1), mean(3), mean(5));
        println!("gain prévu contre l'adversaire type {:.3} (σ {:.3}), corrélation avec le réel {:.3}", mean(0), sd(0), corr(0, 1));
        println!("gain prévu contre l'adversaire réel {:.3} (σ {:.3}), corrélation avec le réel {:.3}", mean(2), sd(2), corr(2, 3));
        for (name, d) in ["dispositif par simulation, adversaire type", "dispositif contre la compo adverse"].iter().zip(&formation_vs) {
            let (n, m) = (d.len() as f64, d.iter().sum::<f64>() / d.len() as f64);
            let sd = (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
            println!("{name} : {m:+.3} ± {:.3} pt par match contre la référence", 2.0 * sd / n.sqrt());
        }
        println!("{seasons} saisons de {} journées, points gagnés par saison grâce aux atouts :", pred_all.len() / seasons);
        println!("{:<8} {:>14} {:>16} {:>16} {:>16} {:>12}", "stock", "d'abord (type)", "meilleures type", "meilleures adv.", "d'abord (adv.)", "après coup");
        for (r, s) in ratios.iter().zip(&stock_acc) {
            let f = |x: f64| x / seasons as f64;
            println!("{:<8} {:>14.3} {:>16.3} {:>16.3} {:>16.3} {:>12.3}", format!("{:.0} %", r * 100.0), f(s[0]), f(s[1]), f(s[2]), f(s[4]), f(s[3]));
        }
    }
    let n = acc[0].3.len() as f64;
    assert!(n > 0.0);
    println!(
        "{} matchs par variante, {:.2} Rotaldo par équipe et par journée (référence)",
        n,
        rotaldos.0 as f64 / rotaldos.1 as f64
    );
    println!("{:<30} {:>7} {:>6} {:>6} {:>6} {:>16}", "contre la référence", "pts/m", "V %", "N %", "buts", "écart (± 2 σ)");
    for ((name, _), (p, w, d, diff, g)) in variants.iter().zip(&acc) {
        let m = diff.iter().sum::<f64>() / n;
        let sd = (diff.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
        println!(
            "{name:<30} {:>7.3} {:>6.1} {:>6.1} {:>6.2} {:>+8.3} ± {:.3}",
            p / n,
            100.0 * *w as f64 / n,
            100.0 * *d as f64 / n,
            *g as f64 / n,
            m,
            2.0 * sd / n.sqrt()
        );
    }
}

/// Moteur de match contre de vrais matchs de ligue MPG (`GET /division/{id}/game-week/{n}/matches`,
/// un fichier JSON par journée) : MPG_MATCHES_DIR=/chemin cargo test matchs_reels -- --ignored --nocapture
#[test]
#[ignore]
fn matchs_reels() {
    use crate::sim::*;
    use serde_json::Value;
    let dir = std::env::var("MPG_MATCHES_DIR").expect("MPG_MATCHES_DIR");
    // compo finale d'un camp : postes 1 à 11 de playersOnPitch, déjà remplacés, notes bonus compris
    let slots = |side: &Value| -> Vec<Slot> {
        let c: Vec<usize> = side["composition"].as_str().unwrap().bytes().map(|b| (b - b'0') as usize).collect();
        let lines: Vec<Line> = std::iter::once(Line::G)
            .chain(std::iter::repeat_n(Line::D, c[0]))
            .chain(std::iter::repeat_n(Line::M, c[1]))
            .chain(std::iter::repeat_n(Line::A, c[2]))
            .collect();
        (1..=11)
            .map(|i| {
                let line = lines[i - 1];
                let id = side["playersOnPitch"][i.to_string()]["playerId"].as_str().unwrap_or("rotaldo");
                let p = &side["players"][id];
                if p.is_null() {
                    return Slot { line, note: 2.5, goals: 0, csc: 0, rotaldo: true, def_bonus: 0.0 };
                }
                let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
                Slot { line, note: f("rating") + f("bonusRating"), goals: f("goals") as u32, csc: f("ownGoals") as u32, rotaldo: false, def_bonus: 0.0 }
            })
            .collect()
    };
    let (mut ok, mut all) = (0, 0);
    for f in std::fs::read_dir(&dir).unwrap() {
        let v: Value = serde_json::from_slice(&std::fs::read(f.unwrap().path()).unwrap()).unwrap();
        for m in v["divisionMatches"].as_array().into_iter().flatten() {
            let (h, a) = (&m["home"], &m["away"]);
            if h["score"].is_null() {
                continue;
            }
            let (hs, as_) = (slots(h), slots(a));
            // Valise à Nanard (removeGoal) : vise un joueur adverse, qui ne marque plus de but MPG
            // (REGLES §7, observé sur ces matchs) ; il garde ses buts réels et compte toujours en défense
            let attack = |me: &Value, s: &[Slot], opp: &Value| {
                let mut s = s.to_vec();
                if let Some(t) = opp["bonuses"]["removeGoal"]["playerId"].as_str() {
                    for i in 1..=11 {
                        if me["playersOnPitch"][i.to_string()]["playerId"].as_str() == Some(t) {
                            s[i - 1].note = s[i - 1].note.min(4.5);
                        }
                    }
                }
                s
            };
            let gh = goals(&attack(h, &hs, a), &as_, true);
            let ga = goals(&attack(a, &as_, h), &hs, false);
            let real = (h["score"].as_u64().unwrap() as u32, a["score"].as_u64().unwrap() as u32);
            all += 1;
            if (gh, ga) == real {
                ok += 1;
            } else {
                println!("{} : simulé {gh}-{ga}, réel {}-{}", m["id"].as_str().unwrap_or("?"), real.0, real.1);
            }
        }
    }
    println!("{ok} scores exacts sur {all}");
    assert!(all > 0 && ok * 100 >= all * 95, "moteur trop loin des vrais scores : {ok}/{all}");
}

/// Compo par simulation : onze complet, même résultat à chaque appel, et une équipe affaiblie fait moins de points.
#[test]
fn compo_par_simulation() {
    let pool = pool();
    let squad: Vec<Scored> = tournament(&pool, 500.0, &[], &[]).players.into_iter().map(|p| p.s).collect();
    let t = Instant::now();
    let l = best_formation_sim(&squad, 1000, crate::sim::Mode::Ligue);
    println!("compo par simulation : {:?}", t.elapsed());
    assert_eq!(l.xi.values().map(Vec::len).sum::<usize>(), 11);
    assert_eq!(best_formation_sim(&squad, 1000, crate::sim::Mode::Ligue).formation, l.formation, "tirages reproductibles");
    let strong = crate::sim::expected_points(&l.compo(), &squad, 2000, 7, crate::sim::Mode::Ligue);
    let weak: Vec<Scored> = squad.iter().cloned().map(|mut s| { s.next_index -= 1.0; s }).collect();
    let low = crate::sim::expected_points(&l.compo(), &weak, 2000, 7, crate::sim::Mode::Ligue);
    assert!(strong > low + 0.3, "{strong} contre {low}");
    assert!((0.5..2.8).contains(&strong), "points attendus plausibles : {strong}");
    // atouts (REGLES §7) : chacun rapporte, le meilleur au moins 0,1 pt, classés du meilleur au moins bon
    let mut l = l;
    rank_bonuses(&mut l, &squad, 2000, &[]);
    println!("atouts : {:?}", l.bonuses.iter().map(|b| (b.name, b.gain)).collect::<Vec<_>>());
    assert!(l.bonuses.iter().all(|b| b.gain > 0.0) && l.bonuses[0].gain >= 0.1);
    assert!(l.bonuses.windows(2).all(|w| w[0].gain >= w[1].gain));
}

/// Effectif de tournoi (250 M€, 18 joueurs, 3 par club) construit de plusieurs façons à la journée d,
/// puis matchs à élimination sur les journées d..d+ROUNDS avec les vraies notes, contre l'effectif actuel.
/// BACKTEST_DIR=/dossier cargo test --release effectif_tournoi -- --ignored --nocapture
#[test]
#[ignore]
fn effectif_tournoi() {
    use crate::mpgstats::{Sample, backtest_samples_season};
    use crate::sim::*;
    use std::collections::HashMap;
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    const ROUNDS: i64 = 4;
    // valeur utilisée par le sac à dos, à partir du joueur noté à la journée d
    type Val = fn(&Scored) -> f64;
    // valeur saison avec un poids de buts par ligne (D, M, A)
    fn sv(s: &Scored, kd: f64, km: f64, ka: f64) -> f64 {
        let k = match s.line { Line::D => kd, Line::M => km, Line::A => ka, Line::G => 0.0 };
        let gr = s.p.goals as f64 / s.p.nb_notes.max(1) as f64;
        (shrunk_average(&s.p, &DEFAULT_WEIGHTS) - 4.5 + gr * k).max(0.0) * s.p.play_rate * if s.available { 1.0 } else { 0.6 }
    }
    // (nom, valeur, part de valeur d'un remplaçant [2e G, champ], valeur par M€ de cote)
    let variants: Vec<(&str, Val, [f64; 2], f64)> = vec![
        ("actuel (pleine valeur)", |s| s.season_value, [1.0, 1.0], 0.0005),
        ("banc 0,3", |s| s.season_value, [0.1, 0.3], 0.0005),
        ("banc 0,15", |s| s.season_value, [0.05, 0.15], 0.0005),
        ("banc 0", |s| s.season_value, [0.0, 0.0], 0.0005),
        ("prix 0,01", |s| s.season_value, [1.0, 1.0], 0.01),
        ("banc 0,15 + prix 0,01", |s| s.season_value, [0.05, 0.15], 0.01),
        ("buts x0 (contrôle)", |s| sv(s, 0.0, 0.0, 0.0), [1.0, 1.0], 0.0005),
        // cost_bonus négatif : tournament_squad_with (doublure du gardien), jeu minimum = −cost_bonus
        ("banc 0,3 + doublure du gardien", |s| s.season_value, [0.1, 0.3], -0.0),
        ("banc 0,3 + doublure + remplaçants ≥ 50 %", |s| s.season_value, [0.1, 0.3], -0.5),
        ("doublure seule", |s| s.season_value, [1.0, 1.0], -0.0),
        ("remplaçants ≥ 50 % + doublure", |s| s.season_value, [1.0, 1.0], -0.5),
        ("remplaçants ≥ 70 % + doublure (app)", |s| s.season_value, [1.0, 1.0], -0.7),
        ("remplaçants ≥ 80 % + doublure", |s| s.season_value, [1.0, 1.0], -0.8),
        ("remplaçants ≥ 90 % + doublure", |s| s.season_value, [1.0, 1.0], -0.9),
    ];
    let rules = SquadRules { size_max: 18, ..Default::default() };
    // [variante] -> (qualifs, matchs, écarts de note du XI final à l'effectif actuel,
    //               écarts de qualification contre 500 adversaires types)
    let mut acc = vec![(0.0, 0u32, Vec::<f64>::new(), Vec::<f64>::new()); variants.len()];
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut common = vec![0.0; variants.len()];
    let leagues = [("Ligue-1", League::L1), ("Premier-League", League::PL), ("Liga", League::LIGA), ("Serie-A", League::SA)];
    // la saison passée garde les cotes d'aujourd'hui (pas d'historique) : SAISON=1 pour la saison en cours seule
    let backs: &[i64] = if std::env::var("SAISON").is_ok_and(|v| v == "1") { &[0] } else { &[0, 1] };
    for ((f, l), back) in leagues.iter().flat_map(|x| backs.iter().map(move |b| (x, *b))) {
        let (f, l) = (*f, *l);
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        // le JSON ne garde la saison passée qu'à partir de la J17 environ
        let first = if back == 0 { 5 } else { 20 };
        let all = backtest_samples_season(&bytes, l, first, back).unwrap();
        if all.is_empty() { continue }
        let last = all.iter().map(|s| s.day).max().unwrap();
        let by: HashMap<(&str, i64), &Sample> = all.iter().map(|s| ((s.stats.id.as_str(), s.day), s)).collect();
        for d in first..=last - ROUNDS + 1 {
            let pool: Vec<Scored> = all
                .iter()
                .filter(|s| s.day == d)
                .map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS))
                .collect();
            // saison passée de Serie A quasi vide dans le JSON
            if pool.len() < 200 {
                continue;
            }
            let squads: Vec<Vec<String>> = variants
                .iter()
                .map(|(_, v, bw, cb)| {
                    let p: Vec<Scored> = pool.iter().cloned().map(|mut s| { s.season_value = v(&s); s }).collect();
                    let inp = SquadInput { pool: &p, budget: 250.0, rules: &rules, price: &|s| s.p.cote, locked: &[], excluded: &[], max_per_club: 3, bench_weight: *bw, cost_bonus: *cb };
                    let r = if cb.is_sign_negative() { tournament_squad_with(SquadInput { cost_bonus: 0.0005, ..inp }, -cb) } else { optimize_squad(inp) };
                    assert!(r.feasible, "{f} J{d} {} joueurs, {} dispo, cote moy {:.1}", p.len(), p.iter().filter(|s| s.available).count(), p.iter().map(|s| s.p.cote).sum::<f64>() / p.len() as f64);
                    r.players.into_iter().map(|x| x.s.p.id).collect()
                })
                .collect();
            for (v, sq) in squads.iter().enumerate() {
                common[v] += sq.iter().filter(|id| squads[0].contains(id)).count() as f64;
            }
            for day in d..d + ROUNDS {
                let perf = |id: &str| {
                    let s = by.get(&(id, day))?;
                    Some(Played { note: s.note?, goals: s.goals, csc: s.csc })
                };
                let finals: Vec<Vec<Slot>> = squads
                    .iter()
                    .map(|sq| {
                        let team: Vec<Scored> = sq
                            .iter()
                            .filter_map(|id| by.get(&(id.as_str(), day)))
                            .map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS))
                            .collect();
                        resolve(&best_formation_sim(&team, 200, Mode::Tournoi).compo(), &perf)
                    })
                    .collect();
                let xi = |v: usize| finals[v].iter().map(|s| s.note).sum::<f64>();
                let opps: Vec<Vec<Slot>> = (0..500).map(|_| opponent(&mut rng)).collect();
                let typ = |v: usize| opps.iter().map(|o| result(&finals[v], o, true, Mode::Tournoi)).sum::<f64>() / 500.0;
                for (v, e) in acc.iter_mut().enumerate() {
                    e.3.push(typ(v) - typ(0));
                    e.0 += result(&finals[v], &finals[0], true, Mode::Tournoi);
                    e.1 += 1;
                    e.2.push(xi(v) - xi(0));
                }
            }
        }
    }
    println!("{} matchs par variante", acc[0].1);
    let k = acc[0].1 as f64 / ROUNDS as f64;
    for ((name, ..), c) in variants.iter().zip(&common) {
        println!("  {name:<40} {:.1} joueurs sur 18 en commun avec l'actuel", c / k);
    }
    println!("{:<40} {:>14} {:>16} {:>18}", "contre l'effectif actuel", "qualif %", "note du XI", "qualif vs type");
    let ms = |d: &[f64]| {
        let n = d.len() as f64;
        let m = d.iter().sum::<f64>() / n;
        (m, 2.0 * (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt() / n.sqrt())
    };
    for ((name, ..), (q, n, diff, typ)) in variants.iter().zip(&acc) {
        let (p, n) = (q / *n as f64, *n as f64);
        let ((m, e), (mt, et)) = (ms(diff), ms(typ));
        println!("{name:<40} {:>5.1} ± {:>4.1} {:>+8.2} ± {:.2} {:>+7.1} ± {:.1} %", 100.0 * p, 200.0 * (p * (1.0 - p) / n).sqrt(), m, e, 100.0 * mt, 100.0 * et);
    }
}

#[test]
fn jeton_mpg_expiration() {
    // en-tête et charge utile d'un JWT, signature factice : {"sub":"x","exp":1800116628}
    let t = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ4IiwiZXhwIjoxODAwMTE2NjI4fQ.sig";
    assert_eq!(crate::mpg::token_exp(t), Some(1800116628));
    assert_eq!(crate::mpg::token_exp("pas-un-jeton"), None);
}

/// Taille d'effectif en ligue : 18 joueurs (2/6/6/4) achetés au mercato, plus des remplaçants pris
/// dans les joueurs restants une fois que toutes les équipes ont leurs 18, comme aux derniers tours.
/// BACKTEST_DIR=/dossier cargo test --release taille_effectif -- --ignored --nocapture
#[test]
#[ignore]
fn taille_effectif() {
    use crate::mpgstats::{Sample, backtest_samples_season};
    use crate::sim::*;
    use std::collections::HashMap;
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    // remplaçants en plus des 18, par ligne G/D/M/A
    let sizes: [(&str, [usize; 4]); 5] = [
        ("18 (2/6/6/4, référence)", [0, 0, 0, 0]),
        ("20 (+1 D, +1 M)", [0, 1, 1, 0]),
        ("22 (+2 D, +2 M)", [0, 2, 2, 0]),
        ("23 (+2 D, +2 M, +1 A)", [0, 2, 2, 1]),
        ("24 (+1 G, +2 D, +2 M, +1 A)", [1, 2, 2, 1]),
    ];
    const TEAMS: usize = 10;
    const DRAFTS: usize = 30;
    // [taille] -> (écarts de points à la référence, Rotaldos, équipes-journées)
    let mut acc = vec![(Vec::<f64>::new(), 0u32, 0u32); sizes.len()];
    let leagues = [("Ligue-1", League::L1), ("Premier-League", League::PL), ("Liga", League::LIGA), ("Serie-A", League::SA)];
    for ((f, l), back) in leagues.iter().flat_map(|x| [(x, 0), (x, 1)]) {
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        // le JSON ne garde la saison passée qu'à partir de la J17 environ
        let first = if back == 0 { 5 } else { 20 };
        let all = backtest_samples_season(&bytes, *l, first, back).unwrap();
        let pool: Vec<&Sample> = all.iter().filter(|s| s.day == first).collect();
        if pool.len() < 300 {
            println!("{f} saison -{back} : {} joueurs à la J{first}, ignorée ({} échantillons, journées {:?})", pool.len(), all.len(), all.iter().map(|s| s.day).min());
            continue;
        }
        let last = all.iter().map(|s| s.day).max().unwrap();
        let by: HashMap<(&str, i64), &Sample> = all.iter().map(|s| ((s.stats.id.as_str(), s.day), s)).collect();
        let r0 = acc[0].1;
        let n0 = acc[0].2;
        let played = all.iter().filter(|s| s.note.is_some()).count();
        println!("{f} saison -{back} : J{first}..J{last}, {} joueurs, {} échantillons dont {played} notés", pool.len(), all.len());
        for _ in 0..DRAFTS {
            // base[t] : les 18 ; extra[t][ligne] : remplaçants dans l'ordre du serpentin
            let mut base: Vec<Vec<&str>> = vec![vec![]; TEAMS];
            let mut extra: Vec<[Vec<&str>; 4]> = vec![Default::default(); TEAMS];
            for (li, (line, n)) in [(Line::G, 2), (Line::D, 6), (Line::M, 6), (Line::A, 4)].into_iter().enumerate() {
                let mut p: Vec<(f64, &str)> = pool
                    .iter()
                    .filter(|s| s.stats.position.line() == line)
                    .map(|s| (s.stats.cote * (0.5 + rnd()), s.stats.id.as_str()))
                    .collect();
                p.sort_by(|a, b| b.0.total_cmp(&a.0));
                let more = sizes.iter().map(|s| s.1[li]).max().unwrap();
                for (i, (_, id)) in p.iter().take((n + more) * TEAMS).enumerate() {
                    let r = i / TEAMS;
                    let t = if r % 2 == 0 { i % TEAMS } else { TEAMS - 1 - i % TEAMS };
                    if r < n { base[t].push(id) } else { extra[t][li].push(id) }
                }
            }
            let squad = |t: usize, k: usize| -> Vec<&str> {
                let mut s = base[t].clone();
                for li in 0..4 {
                    s.extend(extra[t][li].iter().take(sizes[k].1[li]));
                }
                s
            };
            for day in first..=last {
                let perf = |id: &str| {
                    let s = by.get(&(id, day))?;
                    Some(Played { note: s.note?, goals: s.goals, csc: s.csc })
                };
                let finals: Vec<Vec<Vec<Slot>>> = (0..sizes.len())
                    .map(|k| {
                        (0..TEAMS)
                            .map(|t| {
                                let team: Vec<Scored> = squad(t, k)
                                    .iter()
                                    .filter_map(|id| by.get(&(*id, day)))
                                    .map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS))
                                    .collect();
                                resolve(&best_formation(&team).compo(), &perf)
                            })
                            .collect()
                    })
                    .collect();
                let r = (day - first) as usize;
                let mut order: Vec<usize> = (1..TEAMS).collect();
                order.rotate_left(r % (TEAMS - 1));
                order.insert(0, 0);
                for (k, e) in acc.iter_mut().enumerate() {
                    for t in &finals[k] {
                        e.1 += t.iter().filter(|s| s.rotaldo).count() as u32;
                        e.2 += 1;
                    }
                    for i in 0..TEAMS / 2 {
                        let (h, a) = (order[i], order[TEAMS - 1 - i]);
                        let base = result(&finals[0][h], &finals[0][a], true, Mode::Ligue);
                        e.0.push(result(&finals[k][h], &finals[0][a], true, Mode::Ligue) - base);
                        let base = result(&finals[0][a], &finals[0][h], false, Mode::Ligue);
                        e.0.push(result(&finals[k][a], &finals[0][h], false, Mode::Ligue) - base);
                    }
                }
            }
        }
        println!("  Rotaldos/journée (18) : {:.2}", (acc[0].1 - r0) as f64 / (acc[0].2 - n0) as f64);
    }
    println!("{} matchs par taille", acc[0].0.len());
    println!("{:<30} {:>16} {:>18}", "effectif", "pts/m (± 2 σ)", "Rotaldos/journée");
    for ((name, _), (d, r, n)) in sizes.iter().zip(&acc) {
        let m = d.iter().sum::<f64>() / d.len() as f64;
        let sd = (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / d.len() as f64).sqrt();
        println!("{name:<30} {:>+7.3} ± {:.3} {:>18.2}", m, 2.0 * sd / (d.len() as f64).sqrt(), *r as f64 / *n as f64);
    }
}

#[test]
fn incertain_avec_duree_dabsence_est_indisponible() {
    let mut p = pool().remove(0).p;
    p.news_flag = Some(NewsFlag::Doubtful);
    p.injury = None;
    assert_eq!(availability(&p), (true, 0.8));
    p.injury = Some("Lésion à la cuisse (FPL) (1 sem.)".into());
    assert_eq!(availability(&p), (false, 0.0));
}

#[test]
fn compo_contre_adversaire_reel() {
    let pool = pool();
    let squad: Vec<Scored> = tournament(&pool, 500.0, &[], &[]).players.into_iter().map(|p| p.s).collect();
    let l = best_formation_sim(&squad, 400, crate::sim::Mode::Ligue);
    let xi11 = |boost: f64| -> Vec<Scored> {
        let mut v: Vec<Scored> = Vec::new();
        for (line, n) in [(Line::G, 1), (Line::D, 4), (Line::M, 4), (Line::A, 2)] {
            v.extend(pool.iter().filter(|s| s.line == line && s.available).take(n).cloned().map(|mut s| { s.next_index += boost; s.play_prob = 1.0; s }));
        }
        v
    };
    let (weak, strong) = (xi11(-2.0), xi11(2.0));
    assert_eq!((weak.len(), strong.len()), (11, 11));
    let vs = |o: &[Scored]| crate::sim::expected_points_vs(&l.compo(), &squad, 2000, 7, crate::sim::Mode::Ligue, o);
    assert!(vs(&weak) > vs(&strong) + 0.3, "{} contre {}", vs(&weak), vs(&strong));
    // sans adversaire connu : l'adversaire type, comme avant
    assert_eq!(vs(&[]), crate::sim::expected_points(&l.compo(), &squad, 2000, 7, crate::sim::Mode::Ligue));
    let adapted = best_formation_vs(&squad, 400, crate::sim::Mode::Ligue, &strong);
    assert_eq!(adapted.xi.values().map(Vec::len).sum::<usize>(), 11);
}

#[test]
fn jeton_mpg_exp_et_emetteur() {
    let t = "a.eyJleHAiOjE5MDAwMDAwMDAsImlzcyI6Imh0dHBzOi8veC5hdXRoMC5jb20vIn0.c";
    assert_eq!(crate::mpg::token_exp(t), Some(1900000000));
    assert_eq!(crate::mpg::token_iss(t).as_deref(), Some("https://x.auth0.com/"));
}

/// Backtest du prix estimé sur les ventes réelles d'une ligue (leave-one-out), fichiers dans bt/ :
/// cargo test --release prix_ls -- --ignored --nocapture
#[test]
#[ignore]
fn prix_ls() {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Sale { player_id: String, cote: f64, price: f64 }
    let pool: Vec<Scored> = serde_json::from_slice::<Vec<PlayerStats>>(&std::fs::read("bt/players-ls.json").unwrap())
        .unwrap().into_iter().map(|p| score(p, None, &DEFAULT_WEIGHTS)).collect();
    let sales: Vec<Sale> = serde_json::from_slice(&std::fs::read("bt/sales-ls.json").unwrap()).unwrap();
    let rules = SquadRules::default();
    for style in [Style::Prudent, Style::Equilibre, Style::Agressif] {
        for with_hist in [false, true] {
            let (mut ae, mut bias, mut n) = (0.0, 0.0, 0.0);
            for (i, s) in sales.iter().enumerate() {
                let hist: Vec<PastSale> = if with_hist {
                    sales.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, h)| PastSale { cote: h.cote, price: h.price }).collect()
                } else { vec![] };
                let m = Market { managers: 10, budget: 500.0, rules: &rules, style, history: &hist, rivals: &[], knapsack: PLAN_KNAPSACK };
                let est = estimate_prices(&pool, &m);
                let Some(e) = est.get(&s.player_id) else { continue };
                ae += (e - s.price).abs(); bias += e - s.price; n += 1.0;
            }
            println!("{style:?} historique={with_hist}: MAE {:.2}  biais {:+.2}  (n={n})", ae / n, bias / n);
        }
    }
    let mae = sales.iter().map(|s| (s.cote - s.price).abs()).sum::<f64>() / sales.len() as f64;
    println!("référence prix = cote : MAE {mae:.2}");
}

/// Mercato simulé (prix du marché MPG, enchères perdues, rachat) puis saison jouée, par stratégie d'achat.
/// STRATS : une stratégie par ligne "nom|kD|kM|kA|puissance|marge|estim" (marge 0 = mises de plan_bids ;
/// la première ligne sert de référence). Variables : DRAFTS, SIGMA, HYPE, VALNOISE, SEED.
/// BACKTEST_DIR=/chemin STRATS="$(cat f)" cargo test --release mercato -- --ignored --nocapture
#[test]
#[ignore]
fn mercato() {
    use crate::mpgstats::{Sample, backtest_samples};
    use crate::sim::*;
    use std::collections::{HashMap, HashSet};
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    let (drafts, sigma, hype, valnoise) = (env("DRAFTS", 3.0) as usize, env("SIGMA", 0.3), env("HYPE", 0.3), env("VALNOISE", 0.15));
    let (managers, picks, q, mu, sigma_b) = (env("MANAGERS", 0.0) as usize, env("PICKS", 15.0) as usize, env("Q", 0.55), env("MU", 0.1), env("SIGMA_B", 0.2));
    let pnoise = env("PNOISE", 0.4);
    let calib = std::env::var("CALIB").is_ok();
    // MARKET=mpgstats : un autre manager veut le joueur avec la chance `br1` de la taille de ligue (MPG Stats),
    // à un prix tiré dans la loi de ses prix payés ; sinon il reste à la cote
    let mpg_market = std::env::var("MARKET").is_ok_and(|v| v == "mpgstats");
    struct Strat { name: String, k: [f64; 3], pow: f64, margin: f64, est: f64, cap: f64, stars: usize, star_min: f64, lot: usize, target: f64, medk: f64, bw: [f64; 2], cb: f64, star_k: f64, star_a: bool }
    let strats: Vec<Strat> = std::env::var("STRATS").unwrap().lines().filter(|l| !l.trim().is_empty()).map(|l| {
        let f: Vec<&str> = l.split('|').collect();
        let n = |i: usize| f[i].trim().parse::<f64>().unwrap();
        Strat { name: f[0].trim().to_string(), k: [n(1), n(2), n(3)], pow: n(4), margin: n(5), est: n(6), cap: f.get(7).map_or(0.0, |_| n(7)), stars: f.get(8).map_or(0.0, |_| n(8)) as usize, star_min: f.get(9).map_or(0.0, |_| n(9)), lot: f.get(10).map_or(0.0, |_| n(10)) as usize, target: f.get(11).map_or(0.0, |_| n(11)), medk: f.get(12).map_or(0.0, |_| n(12)), bw: [f.get(14).map_or(1.0, |_| n(14)), f.get(13).map_or(1.0, |_| n(13))], cb: f.get(15).map_or(0.0005, |_| n(15)), star_k: f.get(16).map_or(1.0, |_| n(16)), star_a: f.get(17).is_some_and(|_| n(17) == 1.0) }
    }).collect();
    let mut rng = Rng(0x2545_F491_4F6C_DD1D ^ (env("SEED", 0.0) as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
    let normal = |r: &mut Rng| (-2.0 * (1.0 - r.f()).ln()).sqrt() * (std::f64::consts::TAU * r.f()).cos();
    // ratio prix moyen / cote observé sur MPG (champ auctionAvg, ~5 000 joueurs, 7 championnats)
    let ratio = |s: &Scored| {
        let by_line = match s.line { Line::G => 1.07, Line::D => 1.10, Line::M => 1.12, Line::A => 1.28 };
        by_line * if s.p.cote >= 40.0 { 1.3 } else if s.p.cote >= 30.0 { 1.1 } else { 1.0 }
    };
    let value = |s: &Scored, k: [f64; 3], pow: f64| {
        let kk = match s.line { Line::D => k[0], Line::M => k[1], Line::A => k[2], Line::G => 0.0 };
        let gr = s.p.goals as f64 / s.p.nb_notes.max(1) as f64;
        ((shrunk_average(&s.p, &DEFAULT_WEIGHTS) - 4.5 + gr * kk).max(0.0) * s.p.play_rate * if s.available { 1.0 } else { 0.6 }).powf(pow)
    };
    let rules = SquadRules {
        min: HashMap::from([(Line::G, 2), (Line::D, 7), (Line::M, 7), (Line::A, 4)]),
        max: HashMap::from([(Line::G, 2), (Line::D, 7), (Line::M, 7), (Line::A, 4)]),
        size_min: 20,
        size_max: 20,
    };
    // compo : indice + buts (attaquants 3, milieux 1), comme la compo proposée
    let compo_of = |team: &[&Sample]| {
        let squad: Vec<Scored> = team.iter().map(|s| {
            score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)
        }).collect();
        let l = best_formation(&squad);
        Compo {
            xi: Line::ALL.iter().flat_map(|ln| l.xi[ln].iter().map(move |s| (*ln, s.p.id.clone()))).collect(),
            bench: l.bench.iter().map(|s| (s.line, s.p.id.clone())).collect(),
            captain: l.captain.clone(),
            subs: l.subs.iter().map(|t| (t.player_in.clone(), t.player_out.clone(), t.below)).collect(),
            def_bonus: defense_bonus(l.xi[&Line::D].len() as u32),
            atout: None,
        }
    };
    const TEAMS: usize = 10;
    let first = 5;
    let mut acc = vec![(0.0, Vec::<f64>::new()); strats.len()];
    let mut diag = vec![(0.0, 0.0, 0.0, 0u32, 0u32); strats.len()]; // perdues, inutilisé, dépensé, infaisable, effectifs
    for (f, l) in [("Ligue-1", League::L1), ("Premier-League", League::PL), ("Liga", League::LIGA), ("Serie-A", League::SA)] {
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        let all = backtest_samples(&bytes, l, first).unwrap();
        let last = all.iter().map(|s| s.day).max().unwrap();
        let by: HashMap<(&str, i64), &Sample> = all.iter().map(|s| ((s.stats.id.as_str(), s.day), s)).collect();
        let pool: Vec<Scored> = all.iter().filter(|s| s.day == first).map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
        // les 10 % meilleures cotes de chaque ligne : les joueurs « chauds » dont le prix s'envole
        let mut hot: HashSet<String> = HashSet::new();
        for ln in Line::ALL {
            let mut v: Vec<&Scored> = pool.iter().filter(|s| s.line == ln).collect();
            v.sort_by(|a, b| b.p.cote.total_cmp(&a.p.cote));
            hot.extend(v.iter().take(v.len() / 10).map(|s| s.p.id.clone()));
        }
        for _ in 0..drafts {
            let mut squads: Vec<Vec<Vec<String>>> = vec![vec![]; strats.len()];
            for _team in 0..TEAMS {
                // MANAGERS > 0 : marché des vrais mercatos (12/2026). Chacun des MANAGERS − 1 autres vise PICKS joueurs
                // au 1er tour (les meilleures cotes à ses yeux, bruit 0,3) et mise la cote (part Q) ou cote × e^(MU + SIGMA_B z).
                // Prix = plus grosse mise. Un joueur visé est perdu pour le rachat ; les autres restent à la cote.
                let mut tp: HashMap<&str, f64> = HashMap::new();
                let mut taken: HashSet<&str> = HashSet::new();
                if mpg_market {
                    for s in &pool {
                        let law = price_law(s, managers.max(2) as u32);
                        let p = match law {
                            Some(l) if rng.f() < l.br1 => { taken.insert(s.p.id.as_str()); l.quantile(rng.f()).round().max(s.p.cote) }
                            _ => s.p.cote,
                        };
                        tp.insert(s.p.id.as_str(), p);
                    }
                } else if managers > 0 {
                    for _ in 1..managers {
                        let mut v: Vec<(&Scored, f64)> = pool.iter().map(|s| (s, s.p.cote * (pnoise * normal(&mut rng)).exp())).collect();
                        v.sort_by(|a, b| b.1.total_cmp(&a.1));
                        // par poste, comme un effectif : 2 G, 5 D, 5 M, 3 A pour PICKS = 15
                        let quota = |l: Line| ((match l { Line::G => 2.0, Line::D | Line::M => 5.0, Line::A => 3.0 }) * picks as f64 / 15.0).round() as usize;
                        let mut cnt: HashMap<Line, usize> = HashMap::new();
                        let chosen: Vec<&Scored> = v.into_iter().map(|x| x.0).filter(|s| { let c = cnt.entry(s.line).or_insert(0); *c += 1; *c <= quota(s.line) }).collect();
                        for s in chosen {
                            let bid = if rng.f() < q { s.p.cote } else { (s.p.cote * (mu + sigma_b * normal(&mut rng)).exp()).round().max(s.p.cote) };
                            let e = tp.entry(s.p.id.as_str()).or_insert(0.0);
                            *e = e.max(bid);
                            taken.insert(s.p.id.as_str());
                        }
                    }
                    for s in &pool {
                        tp.entry(s.p.id.as_str()).or_insert(s.p.cote);
                    }
                    if calib && _team == 0 {
                        for (lo, hi) in [(0.0, 19.0), (20.0, 29.0), (30.0, 999.0)] {
                            let sold: Vec<f64> = pool.iter().filter(|s| taken.contains(s.p.id.as_str()) && s.p.cote >= lo && s.p.cote <= hi).map(|s| tp[s.p.id.as_str()] / s.p.cote).collect();
                            let mut c: Vec<f64> = sold.iter().copied().filter(|r| *r > 1.0).collect();
                            c.sort_by(f64::total_cmp);
                            println!("calib {managers} managers cote {lo}-{hi}: vendus {} à la cote {:.0}% disputés méd {:.2}", sold.len(), 100.0 * (sold.len() - c.len()) as f64 / sold.len().max(1) as f64, c.get(c.len() / 2).copied().unwrap_or(0.0));
                        }
                    }
                } else {
                    for s in &pool {
                        let z = normal(&mut rng);
                        let h = if hot.contains(&s.p.id) { 1.0 + hype } else { 1.0 };
                        tp.insert(s.p.id.as_str(), (s.p.cote * ratio(s) * (sigma * z).exp() * h).round().max(s.p.cote));
                    }
                }
                let noise: HashMap<&str, f64> = pool.iter().map(|s| (s.p.id.as_str(), (valnoise * normal(&mut rng)).exp())).collect();
                for (vi, st) in strats.iter().enumerate() {
                    let pv: Vec<Scored> = pool.iter().cloned().map(|mut s| { s.season_value = value(&s, st.k, st.pow) * noise[s.p.id.as_str()]; s }).collect();
                    // target > 0 : mise qui gagne avec cette chance d'après les prix MPG Stats (comme l'app) ;
                    // medk > 0 : médiane MPG Stats × medk ; sinon cote × ratio × est. Repli : cote × ratio × est.
                    let n = managers.max(2) as u32;
                    let est = |s: &Scored| {
                        let law = price_law(s, n);
                        match law {
                            Some(l) if st.target > 0.0 => bid_for(&l, l.br1, st.target, s.p.cote),
                            Some(l) if st.medk > 0.0 => (l.q[3] * st.medk).round().max(s.p.cote),
                            _ => (s.p.cote * ratio(s) * st.est).round().max(s.p.cote),
                        }
                    };
                    // plafond de cote (aucun joueur au-dessus) et stars imposées (les meilleures valeurs au-dessus de star_min)
                    let cap_ex: Vec<String> = pv.iter().filter(|s| st.cap > 0.0 && s.p.cote > st.cap).map(|s| s.p.id.clone()).collect();
                    let mut cand: Vec<&Scored> = pv.iter().filter(|s| st.stars > 0 && s.p.cote >= st.star_min && (!st.star_a || s.line == Line::A)).collect();
                    cand.sort_by(|a, b| b.season_value.total_cmp(&a.season_value));
                    let star_lock: Vec<String> = cand.iter().take(st.stars).map(|s| s.p.id.clone()).collect();
                    // stars « à la loterie » : les `lot` meilleures valeurs au-dessus de star_min, misées à la cote + 1
                    let mut lc: Vec<&Scored> = pv.iter().filter(|s| st.lot > 0 && s.p.cote >= st.star_min).collect();
                    lc.sort_by(|a, b| b.season_value.total_cmp(&a.season_value));
                    let lot: HashSet<String> = lc.iter().take(st.lot).map(|s| s.p.id.clone()).collect();
                    let est = |s: &Scored| if lot.contains(&s.p.id) { s.p.cote + 1.0 } else { est(s) };
                    let r1 = optimize_squad(SquadInput { pool: &pv, budget: 500.0, rules: &rules, price: &est, locked: &star_lock, excluded: &cap_ex, max_per_club: 0, bench_weight: st.bw, cost_bonus: st.cb });
                    if !r1.feasible { diag[vi].3 += 1; continue }
                    let mut bids: Vec<(String, f64)> = if st.margin == 0.0 {
                        let surplus = (500.0 - r1.total_cost).max(0.0);
                        let spread = surplus - (surplus * 0.2).round();
                        // surplus réparti selon la valeur comptée : pleine pour un titulaire, `bw` pour un remplaçant
                        let cv = |p: &Picked| p.s.season_value * if p.starter { 1.0 } else { st.bw[(p.s.line != Line::G) as usize] };
                        let tv = r1.players.iter().map(cv).sum::<f64>().max(1e-9);
                        r1.players.iter().map(|p| (p.s.p.id.clone(), p.cost + (spread * cv(p) / tv).floor())).collect()
                    } else {
                        r1.players.iter().map(|p| (p.s.p.id.clone(), (p.cost * st.margin).round())).collect()
                    };
                    // star_k : mise des stars imposées multipliée (surpayer pour être sûr de les avoir)
                    for b in bids.iter_mut().filter(|b| star_lock.contains(&b.0)) { b.1 = (b.1 * st.star_k).round() }
                    for b in bids.iter_mut().filter(|b| lot.contains(&b.0)) {
                        b.1 = pv.iter().find(|s| s.p.id == b.0).unwrap().p.cote + 1.0;
                    }
                    let tot: f64 = bids.iter().map(|b| b.1).sum();
                    if tot > 500.0 { for b in bids.iter_mut() { b.1 = (b.1 * 500.0 / tot).floor() } }
                    let (won, lost): (Vec<_>, Vec<_>) = bids.iter().partition(|(id, b)| *b >= tp[id.as_str()]);
                    let paid: HashMap<&str, f64> = won.iter().map(|(id, b)| (id.as_str(), *b)).collect();
                    let locked: Vec<String> = won.iter().map(|(id, _)| id.clone()).collect();
                    let excl: Vec<String> = lost.iter().map(|(id, _)| id.clone()).chain(cap_ex.iter().cloned())
                        .chain(taken.iter().filter(|id| !paid.contains_key(*id)).map(|id| id.to_string())).collect();
                    let r2 = if locked.len() == 20 { r1.clone() } else {
                        let price = |s: &Scored| *paid.get(s.p.id.as_str()).unwrap_or(&tp[s.p.id.as_str()]);
                        let mut r = optimize_squad(SquadInput { pool: &pv, budget: 500.0, rules: &rules, price: &price, locked: &locked, excluded: &excl, max_per_club: 0, bench_weight: st.bw, cost_bonus: st.cb });
                        if !r.feasible {
                            diag[vi].3 += 1;
                            r = optimize_squad(SquadInput { pool: &pv, budget: 1e9, rules: &rules, price: &price, locked: &locked, excluded: &excl, max_per_club: 0, bench_weight: st.bw, cost_bonus: st.cb });
                        }
                        r
                    };
                    let spent: f64 = r2.players.iter().map(|p| *paid.get(p.s.p.id.as_str()).unwrap_or(&tp[p.s.p.id.as_str()])).sum();
                    diag[vi].0 += lost.len() as f64;
                    diag[vi].1 += (500.0 - spent).max(0.0);
                    diag[vi].2 += spent;
                    diag[vi].4 += 1;
                    squads[vi].push(r2.players.into_iter().map(|p| p.s.p.id).collect());
                }
            }
            if squads.iter().any(|s| s.len() != TEAMS) { continue }
            for day in first..=last {
                let perf = |id: &str| { let s = by.get(&(id, day))?; Some(Played { note: s.note?, goals: s.goals, csc: s.csc }) };
                let finals: Vec<Vec<Vec<Slot>>> = squads.iter().map(|sv| sv.iter().map(|sq| {
                    let team: Vec<&Sample> = sq.iter().filter_map(|id| by.get(&(id.as_str(), day)).copied()).collect();
                    resolve(&compo_of(&team), &perf)
                }).collect()).collect();
                let r = (day - first) as usize;
                let mut order: Vec<usize> = (1..TEAMS).collect();
                order.rotate_left(r % (TEAMS - 1));
                order.insert(0, 0);
                for i in 0..TEAMS / 2 {
                    let (h, a) = if r % 2 == 0 { (order[i], order[TEAMS - 1 - i]) } else { (order[TEAMS - 1 - i], order[i]) };
                    let res = |v: usize| [result(&finals[v][h], &finals[0][a], true, Mode::Ligue), result(&finals[v][a], &finals[0][h], false, Mode::Ligue)];
                    let base = res(0);
                    for (v, e) in acc.iter_mut().enumerate() {
                        for (p, b) in res(v).into_iter().zip(base) { e.0 += p; e.1.push(p - b); }
                    }
                }
            }
        }
    }
    let n = acc[0].1.len() as f64;
    println!("{n} matchs par stratégie (σ prix {sigma}, chaleur {hype}, bruit de valeur {valnoise})");
    println!("{:<34} {:>6} {:>16} {:>8} {:>8} {:>8} {:>6}", "contre la référence", "pts/m", "écart (± 2 σ)", "perdues", "inutilisé", "dépensé", "infais.");
    for ((st, (p, d)), g) in strats.iter().zip(&acc).zip(&diag) {
        let m = d.iter().sum::<f64>() / n;
        let sd = (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
        let c = g.4.max(1) as f64;
        println!("{:<34} {:>6.3} {:>+8.3} ± {:.3} {:>8.1} {:>8.0} {:>8.0} {:>6}", st.name, p / n, m, 2.0 * sd / n.sqrt(), g.0 / c, g.1 / c, g.2 / c, g.3);
    }
}

#[test]
fn buts_dans_lindice_selon_la_ligne() {
    let sans = Weights { goal_index: [0.0; 4], ..DEFAULT_WEIGHTS };
    for p in ingest::load(&std::fs::read("seed/l1-2026-12-17.json").unwrap(), "seed.json", League::L1).unwrap().players {
        let (a, b) = (score(p.clone(), None, &DEFAULT_WEIGHTS), score(p, None, &sans));
        assert_eq!(b.goal_edge, 0.0);
        match a.line {
            Line::G | Line::D => assert_eq!((a.goal_edge, a.next_index), (0.0, b.next_index)),
            _ => assert!(a.goal_edge >= 0.0 && (a.next_index - b.next_index - a.goal_edge).abs() < 0.011),
        }
        assert!(a.line != Line::A || a.goal_edge >= 3.0 * a.p.goals as f64 / a.p.nb_notes.max(1) as f64 - 0.01);
    }
}

#[test]
fn autres_managers_font_les_prix() {
    use std::collections::HashMap;
    let pool = pool();
    let rules = SquadRules::default();
    let id = "L1-florian-thauvin";
    let s = pool.iter().find(|s| s.p.id == id).unwrap();
    let others: Vec<_> = pool.iter().filter(|o| o.p.id != id).take(10).collect();
    let buys = |who: &str, mult: f64| -> Vec<(String, Option<f64>, String)> {
        others.iter().map(|o| (o.p.id.clone(), Some((o.p.cote * mult).round()), who.to_string())).collect()
    };
    let m = |rivals: &[Rival], managers| estimate_prices(&pool, &Market { managers, budget: 500.0, rules: &rules, style: Style::Equilibre, history: &[], rivals, knapsack: PLAN_KNAPSACK })[id];
    let none = m(&[], 2);
    // un manager actif à qui il reste beaucoup pour peu de places : le prix monte
    let rich = rivals_from(&pool, &buys("riche", 1.0001), 500.0, &rules);
    let mut rich_active = rich.clone();
    rich_active[0].passive = false;
    rich_active[0].left = 400.0;
    rich_active[0].need = HashMap::from([(s.line, 1), (Line::G, 1)]);
    assert!(m(&rich_active, 2) > none, "pression : {none} -> {}", m(&rich_active, 2));
    // le même, passif (tout acheté à la cote) : rien ne change
    let mut passive = rich_active.clone();
    passive[0].passive = true;
    assert_eq!(m(&passive, 2), none);
    assert!(rivals_from(&pool, &buys("bot", 1.0), 500.0, &rules)[0].passive);
    // un manager presque à sec : on ne mise pas plus que ce qu'il peut payer, ni sous la cote
    let mut broke = rich_active.clone();
    broke[0].left = 5.0;
    assert_eq!(m(&broke, 2), s.p.cote);
    // un manager sans achat (budget entier) : pas de plafond
    assert_eq!(m(&broke, 3), m(&[], 3));
}

#[test]
fn marge_selon_le_nombre_de_managers() {
    let pool = pool();
    let rules = SquadRules::default();
    let id = "L1-florian-thauvin";
    let m = |managers, style| estimate_prices(&pool, &Market { managers, budget: 500.0, rules: &rules, style, history: &[], rivals: &[], knapsack: PLAN_KNAPSACK })[id];
    assert!(m(2, Style::Equilibre) < m(6, Style::Equilibre) && m(6, Style::Equilibre) < m(10, Style::Equilibre));
    assert!(m(8, Style::Prudent) < m(8, Style::Equilibre) && m(8, Style::Equilibre) < m(8, Style::Agressif));
}

#[test]
fn mises_par_chance_de_gagner() {
    let mut pool = pool();
    let rules = SquadRules::default();
    let id = "L1-florian-thauvin";
    let cote = pool.iter().find(|s| s.p.id == id).unwrap().p.cote;
    let law = |br1: f64| PriceLaw { n: 100, q: [cote, cote, cote * 1.1, cote * 1.3, cote * 1.6, cote * 2.0, cote * 3.0], br1 };
    let set = |pool: &mut Vec<Scored>, br1: f64| pool.iter_mut().find(|s| s.p.id == id).unwrap().p.auction = Some([None, Some(law(br1)), None, None]);
    let m = |style| Market { managers: 6, budget: 500.0, rules: &rules, style, history: &[], rivals: &[], knapsack: PLAN_KNAPSACK };
    // joueur que les autres achètent rarement : on mise la cote, et on gagne presque à coup sûr
    set(&mut pool, 0.1);
    let s = pool.iter().find(|s| s.p.id == id).unwrap().clone();
    assert_eq!(estimate_prices(&pool, &m(Style::Equilibre))[id], cote);
    assert!(win_prob(&s, &m(Style::Equilibre), cote).unwrap() >= 0.9);
    // joueur très demandé : plus de chance visée = mise plus haute, et la chance croît avec la mise
    set(&mut pool, 0.9);
    let s = pool.iter().find(|s| s.p.id == id).unwrap().clone();
    let (p, e, a) = (estimate_prices(&pool, &m(Style::Prudent))[id], estimate_prices(&pool, &m(Style::Equilibre))[id], estimate_prices(&pool, &m(Style::Agressif))[id]);
    assert!(cote < p && p < e && e < a, "{cote} {p} {e} {a}");
    let w = |b| win_prob(&s, &m(Style::Equilibre), b).unwrap();
    assert!(w(cote) < w(e) && w(e) < w(a) && (w(e) - 0.6).abs() < 0.03, "{} {} {}", w(cote), w(e), w(a));
    // sans prix MPG Stats : repli sur l'estimation par ratio, sans chance de gagner
    pool.iter_mut().find(|s| s.p.id == id).unwrap().p.auction = None;
    let s = pool.iter().find(|s| s.p.id == id).unwrap().clone();
    assert!(win_prob(&s, &m(Style::Equilibre), cote).is_none());
    assert!(estimate_prices(&pool, &m(Style::Equilibre))[id] >= cote);
}

/// Mercato complet sur plusieurs tours d'enchères à l'aveugle, puis saison avec les vraies notes.
/// Notre équipe suit `plan_bids` à chaque tour (prix déjà payés dans la draft, budget des autres managers) ;
/// les MANAGERS − 1 autres visent les meilleures cotes (bruitées) de leurs postes à remplir : au 1er tour, mise tirée
/// dans la loi de prix MPG Stats ; ensuite, leur reste par place × cote / cote moyenne visée ; une part PASSIVE mise la cote.
/// STRATS : "nom|style|remplaçant G|remplaçant champ|bonus par M€", la première ligne sert de référence.
/// BACKTEST_DIR=/chemin MANAGERS=6 DRAFTS=20 cargo test --release mercato_tours -- --ignored --nocapture
#[test]
#[ignore]
fn mercato_tours() {
    use crate::mpgstats::{Sample, backtest_samples};
    use crate::sim::*;
    use std::collections::{HashMap, HashSet};
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
    let dir = std::env::var("BACKTEST_DIR").expect("BACKTEST_DIR");
    let (managers, drafts, passive_p) = (env("MANAGERS", 6.0) as usize, env("DRAFTS", 10.0) as usize, env("PASSIVE", 0.2));
    struct Strat { name: String, style: Style, ks: ([f64; 2], f64) }
    let strats: Vec<Strat> = std::env::var("STRATS")
        .unwrap_or("app|equilibre|1|1|0.0005\nbanc 0,15 + prix 0,01|equilibre|0.05|0.15|0.01".into())
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('|').map(str::trim).collect();
            let n = |i: usize| f[i].parse::<f64>().unwrap();
            let style = match f[1] { "prudent" => Style::Prudent, "agressif" => Style::Agressif, _ => Style::Equilibre };
            Strat { name: f[0].into(), style, ks: ([n(2), n(3)], n(4)) }
        })
        .collect();
    let normal = |r: &mut Rng| (-2.0 * (1.0 - r.f()).ln()).sqrt() * (std::f64::consts::TAU * r.f()).cos();
    // l'app vise 18 + 1 D + 1 M ; les autres le minimum
    let rules = SquadRules { size_max: 20, ..SquadRules::default() };
    let legal = SquadRules::default();
    let compo_of = |team: &[&Sample]| {
        let squad: Vec<Scored> = team.iter().map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
        best_formation(&squad).compo()
    };
    // [stratégie] -> (écarts de points par match à la référence, points, dépensé, mises perdues, tours)
    let mut acc: Vec<(Vec<f64>, f64, f64, f64, f64)> = strats.iter().map(|_| (vec![], 0.0, 0.0, 0.0, 0.0)).collect();
    let mut runs = 0usize;
    let mut matches_per_run = 0.0;
    for (fi, (f, l)) in [("Ligue-1", League::L1), ("Premier-League", League::PL), ("Liga", League::LIGA), ("Serie-A", League::SA)].into_iter().enumerate() {
        let Ok(bytes) = std::fs::read(format!("{dir}/{f}.json")) else { continue };
        let first = 5;
        let all = backtest_samples(&bytes, l, first).unwrap();
        let last = all.iter().map(|s| s.day).max().unwrap();
        let by: HashMap<(&str, i64), &Sample> = all.iter().map(|s| ((s.stats.id.as_str(), s.day), s)).collect();
        let pool: Vec<Scored> = all.iter().filter(|s| s.day == first).map(|s| score(s.stats.clone(), s.fx, &DEFAULT_WEIGHTS)).collect();
        let by_id: HashMap<&str, &Scored> = pool.iter().map(|s| (s.p.id.as_str(), s)).collect();
        for d in 0..drafts {
            // par stratégie : notre effectif ; adversaires : ceux du mercato de la référence (mêmes pour toutes)
            let mut squads: Vec<Vec<String>> = vec![];
            let mut rival_teams: Vec<Vec<String>> = vec![];
            for (si, st) in strats.iter().enumerate() {
                // mêmes autres managers pour toutes les stratégies d'une draft
                let mut rng = Rng((0x9E37_79B9_7F4A_7C15u64 ^ ((fi * 1000 + d) as u64 + 1).wrapping_mul(0xD1B5_4A32_D192_ED03) ^ (env("SEED", 0.0) as u64).wrapping_mul(0x2545_F491_4F6C_DD1D)) | 1);
                struct Mgr { left: f64, need: HashMap<Line, u32>, passive: bool, team: Vec<String> }
                let mut others: Vec<Mgr> = (1..managers)
                    .map(|_| Mgr { left: 500.0, need: Line::ALL.iter().map(|l| (*l, legal.min_of(*l))).collect(), passive: rng.f() < passive_p, team: vec![] })
                    .collect();
                let (mut mine, mut my_left): (Vec<Scored>, f64) = (vec![], 500.0);
                let mut taken: HashSet<String> = HashSet::new();
                let mut sales: Vec<(String, Option<f64>, String)> = vec![];
                let mut rounds = 0.0;
                for round in 1..=6 {
                    let my_need: u32 = Line::ALL.iter().map(|l| (rules.min_of(*l) + matches!(l, Line::D | Line::M) as u32).saturating_sub(mine.iter().filter(|s| s.line == *l).count() as u32)).sum();
                    if my_need == 0 && others.iter().all(|o| o.need.values().sum::<u32>() == 0) {
                        break;
                    }
                    rounds += 1.0;
                    let rem: Vec<Scored> = pool.iter().filter(|s| !taken.contains(&s.p.id)).cloned().collect();
                    // (joueur) -> [(mise, manager)] ; 0 = nous
                    let mut bids: HashMap<String, Vec<(f64, usize)>> = HashMap::new();
                    if my_need > 0 {
                        let hist: Vec<PastSale> = sales.iter().filter_map(|(id, p, _)| Some(PastSale { cote: by_id[id.as_str()].p.cote, price: (*p)? })).collect();
                        let rv = rivals_from(&pool, &sales, 500.0, &legal);
                        let m = Market { managers: managers as u32, budget: 500.0, rules: &rules, style: st.style, history: &hist, rivals: &rv, knapsack: st.ks };
                        let plan = plan_bids(&rem, &m, my_left, &mine, &[]);
                        let tot: f64 = plan.bids.iter().map(|b| b.bid).sum();
                        let k = if tot > my_left { my_left / tot } else { 1.0 };
                        for b in &plan.bids {
                            bids.entry(b.player.p.id.clone()).or_default().push(((b.bid * k).floor().max(b.player.p.cote), 0));
                        }
                    }
                    for (oi, o) in others.iter().enumerate() {
                        let places: u32 = o.need.values().sum();
                        if places == 0 {
                            continue;
                        }
                        // les meilleures cotes à ses yeux, poste par poste
                        let mut targets: Vec<&Scored> = vec![];
                        for ln in Line::ALL {
                            let mut v: Vec<(&Scored, f64)> = rem.iter().filter(|s| s.line == ln).map(|s| (s, s.p.cote * (0.35 * normal(&mut rng)).exp())).collect();
                            v.sort_by(|a, b| b.1.total_cmp(&a.1));
                            targets.extend(v.iter().take(o.need[&ln] as usize).map(|x| x.0));
                        }
                        let avg_cote = targets.iter().map(|s| s.p.cote).sum::<f64>() / targets.len().max(1) as f64;
                        let mut mine_bids: Vec<(&Scored, f64)> = targets
                            .iter()
                            .map(|s| {
                                let b = if o.passive {
                                    s.p.cote
                                } else if round == 1 {
                                    price_law(s, managers as u32).map_or(s.p.cote * (0.1 + 0.2 * normal(&mut rng)).exp(), |law| law.quantile(rng.f()))
                                } else {
                                    s.p.cote * (o.left / places as f64 / avg_cote.max(1.0)).clamp(1.0, 3.0) * (0.15 * normal(&mut rng)).exp()
                                };
                                (*s, b.round().max(s.p.cote))
                            })
                            .collect();
                        // jamais plus que son reste
                        let tot: f64 = mine_bids.iter().map(|x| x.1).sum();
                        if tot > o.left {
                            for x in mine_bids.iter_mut() {
                                x.1 = (x.1 * o.left / tot).floor().max(x.0.p.cote);
                            }
                        }
                        for (s, b) in mine_bids {
                            bids.entry(s.p.id.clone()).or_default().push((b, oi + 1));
                        }
                    }
                    // la plus grosse mise gagne (égalité : tirage)
                    for (id, mut v) in bids {
                        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(if rng.f() < 0.5 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater }));
                        let (price, who) = v[0];
                        let s = by_id[id.as_str()];
                        taken.insert(id.clone());
                        if who == 0 {
                            mine.push(s.clone());
                            my_left -= price;
                        } else {
                            let o = &mut others[who - 1];
                            o.left -= price;
                            *o.need.get_mut(&s.line).unwrap() -= 1;
                            o.team.push(id.clone());
                            sales.push((id.clone(), Some(price), format!("m{who}")));
                            if v.iter().any(|x| x.1 == 0) {
                                acc[si].3 += 1.0;
                            }
                        }
                    }
                }
                // fin du mercato : postes encore vides complétés à la cote (MPG)
                let mut rest: Vec<&Scored> = pool.iter().filter(|s| !taken.contains(&s.p.id)).collect();
                rest.sort_by(|a, b| b.season_value.total_cmp(&a.season_value));
                for ln in Line::ALL {
                    let miss = legal.min_of(ln).saturating_sub(mine.iter().filter(|s| s.line == ln).count() as u32);
                    let pick: Vec<&Scored> = rest.iter().filter(|s| s.line == ln && !taken.contains(&s.p.id)).take(miss as usize).copied().collect();
                    for s in pick {
                        taken.insert(s.p.id.clone());
                        my_left -= s.p.cote;
                        mine.push(s.clone());
                    }
                    for o in others.iter_mut() {
                        let miss = o.need[&ln];
                        let pick: Vec<&Scored> = rest.iter().filter(|s| s.line == ln && !taken.contains(&s.p.id)).take(miss as usize).copied().collect();
                        for s in pick {
                            taken.insert(s.p.id.clone());
                            o.team.push(s.p.id.clone());
                        }
                    }
                }
                acc[si].2 += 500.0 - my_left;
                acc[si].4 += rounds;
                squads.push(mine.iter().map(|s| s.p.id.clone()).collect());
                if si == 0 {
                    rival_teams = others.into_iter().map(|o| o.team).collect();
                }
            }
            // saison : chaque journée, notre effectif contre chacun des autres, à domicile une fois sur deux
            let mut pts = vec![0.0; strats.len()];
            for day in first..=last {
                let perf = |id: &str| {
                    let s = by.get(&(id, day))?;
                    Some(Played { note: s.note?, goals: s.goals, csc: s.csc })
                };
                let team = |ids: &[String]| -> Vec<Slot> {
                    let t: Vec<&Sample> = ids.iter().filter_map(|id| by.get(&(id.as_str(), day)).copied()).collect();
                    resolve(&compo_of(&t), &perf)
                };
                let opps: Vec<Vec<Slot>> = rival_teams.iter().map(|t| team(t)).collect();
                for (si, sq) in squads.iter().enumerate() {
                    let me = team(sq);
                    for (k, o) in opps.iter().enumerate() {
                        pts[si] += result(&me, o, (day as usize + k) % 2 == 0, Mode::Ligue);
                    }
                }
            }
            let games = ((last - first + 1) as usize * rival_teams.len()) as f64;
            runs += 1;
            for si in 0..strats.len() {
                acc[si].1 += pts[si];
                acc[si].0.push((pts[si] - pts[0]) / games);
            }
            matches_per_run = games;
        }
    }
    assert!(runs > 0);
    // écart moyen par mercato : les matchs d'un même mercato ne sont pas indépendants
    let n = acc[0].0.len() as f64;
    println!("{runs} mercatos de {managers} managers, {} matchs par stratégie", runs as f64 * matches_per_run);
    println!("{:<28} {:>7} {:>16} {:>9} {:>8} {:>6}", "stratégie", "pts/m", "écart (± 2 σ)", "dépensé", "perdues", "tours");
    for (st, (diff, p, spent, lost, rounds)) in strats.iter().zip(&acc) {
        let m = diff.iter().sum::<f64>() / n;
        let sd = (diff.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
        let r = runs as f64;
        println!("{:<28} {:>7.3} {:>+8.3} ± {:.3} {:>9.0} {:>8.1} {:>6.1}", st.name, p / (r * matches_per_run), m, 2.0 * sd / n.sqrt(), spent / r, lost / r, rounds / r);
    }
}

#[test]
fn fin_de_mercato_rivaux_riches() {
    use std::collections::HashMap;
    let pool = pool();
    let rules = SquadRules::default();
    // effectif complet sauf un attaquant, 15 M€ en poche
    let mut owned: Vec<Scored> = vec![];
    for (l, n) in [(Line::G, 2), (Line::D, 7), (Line::M, 7), (Line::A, 3)] {
        owned.extend(pool.iter().filter(|s| s.line == l).take(n).cloned());
    }
    // un rival actif, riche, à qui il manque un attaquant : il pousse le prix de tous les attaquants
    let taken: Vec<(String, Option<f64>, String)> = pool.iter().filter(|s| !owned.iter().any(|o| o.p.id == s.p.id)).take(10).map(|s| (s.p.id.clone(), Some(s.p.cote + 1.0), "riche".to_string())).collect();
    let mut rivals = rivals_from(&pool, &taken, 500.0, &rules);
    rivals[0].left = 300.0;
    rivals[0].need = HashMap::from([(Line::A, 1)]);
    let m = Market { managers: 2, budget: 500.0, rules: &rules, style: Style::Equilibre, history: &[], rivals: &rivals, knapsack: PLAN_KNAPSACK };
    let plan = plan_bids(&pool, &m, 15.0, &owned, &[]);
    assert!(plan.feasible && plan.bids.len() == 1 && plan.bids[0].player.line == Line::A, "{:?}", plan.bids.len());
    assert!(plan.bids[0].bid <= 15.0 && plan.bids[0].bid >= plan.bids[0].player.p.cote);
}
