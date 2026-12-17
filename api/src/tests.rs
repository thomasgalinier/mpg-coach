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
        fd_id: 1,
        league: League::L1,
        matchday: 15,
        utc_date: chrono::DateTime::from_timestamp(1_799_000_000, 0).unwrap(),
        status: "TIMED".into(),
        home_fd_id: 1,
        away_fd_id: 2,
        home_name: "A".into(),
        away_name: "B".into(),
        home_goals: None,
        away_goals: None,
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
