# Chantiers

## 1. Simulation de matchs MPG entiers

Fait (18/12/2026) : `sim.rs` rejoue une journée passée avec les vraies notes, buts et CSC (changements tactiques, remplacements automatiques à −1 par ligne, Rotaldos et leurs CSC, bonus défense, capitaine, buts MPG, arrêt du gardien). `tests::simulation` tire 30 mercatos de 10 équipes par championnat et fait jouer chaque variante de compo contre l'app actuelle, sur les journées 5 et suivantes des 4 grands championnats (13 200 matchs par variante).

Résultats 2026/27 :
- l'app bat un manager « naïf » (moyenne saison, absences ignorées) de **+0,23 pt par match** ;
- les changements tactiques rapportent **+0,19 pt par match** ; seuils relevés d'un point grâce à la simulation (+0,09) ;
- capitaine : +0,03 ; pénalité de risque de `lineup_score` (2,2) : déjà au meilleur réglage.

Le moteur est vérifié sur 90 vrais matchs de ligue MPG (`tests::matchs_reels`, journées relevées par `GET /division/{id}/game-week/{n}/matches`) : 89 scores exacts. Le seul écart est un gardien à 8 sans arrêt MPG (REGLES §5.3, à vérifier).

Reste à régler avec la simulation :
- le choix du dispositif (aujourd'hui une somme d'indices + bonus défense, sans buts MPG) ;
- la composition et l'ordre du banc ;
- les atouts (pas encore simulés) ;
- l'arrêt MPG du gardien dans le choix de la compo.

## 2. Ensuite

- Synchro MPG : les tournois sont importés (`mpg.rs`). Reste les **ligues**. Ce qu'on sait (18/12/2026) :
  - tuile `type: "league"` du tableau de bord (`leagueId`, `championshipId`, `status`) ; `GET /league/{id}` donne `divisionsIds` de la saison en cours et `divisions.{n}.usersIds` ; `GET /user` donne l'id MPG du compte ;
  - `GET /division/{id}` : `usersTeams` (utilisateur → équipe), `liveState`, `mercatoState` ; `GET /teams/division/{id}` : effectif de chaque équipe (`squad` par `mpg_championship_player_{k}`, prix payé) et budget restant ;
  - `GET /division/{id}/game-week/{n}/matches` : compos finales, notes, buts, atouts utilisés, score ;
  - la ligue de Thomas (Ligue 1+, saison 2) n'a pas encore de division : son mercato doit démarrer le 02/01/2027. À reprendre à ce moment-là, avec `/division/{id}/coach` (stock d'atouts, adversaire) qui répond 403 hors saison.
- Atouts : conseillés dans la Compo avec une heuristique. À régler par la simulation (atout selon le stock et l'adversaire).
- Mode Expert : ventes à la cote et achats au mercato quotidien (§9).
