# Chantiers

## 1. Simulation de matchs MPG entiers

Fait (18/12/2026) : `sim.rs` rejoue une journée passée avec les vraies notes, buts et CSC (changements tactiques, remplacements automatiques à −1 par ligne, Rotaldos et leurs CSC, bonus défense, capitaine, buts MPG, arrêt du gardien). `tests::simulation` tire 30 mercatos de 10 équipes par championnat et fait jouer chaque variante de compo contre l'app actuelle, sur les journées 5 et suivantes des 4 grands championnats (13 200 matchs par variante).

Résultats 2026/27 :
- l'app bat un manager « naïf » (moyenne saison, absences ignorées) de **+0,23 pt par match** ;
- les changements tactiques rapportent **+0,19 pt par match** ; seuils relevés d'un point grâce à la simulation (+0,09) ;
- capitaine : +0,03 ; pénalité de risque de `lineup_score` (2,2) : déjà au meilleur réglage.

Le moteur est vérifié sur 90 vrais matchs de ligue MPG (`tests::matchs_reels`, journées relevées par `GET /division/{id}/game-week/{n}/matches`) : 89 scores exacts. Le seul écart est un gardien à 8 sans arrêt MPG (REGLES §5.3, à vérifier).

Compo choisie par simulation (18/12/2026) : pour chaque dispositif, 1 000 matchs tirés au hasard contre un adversaire type (notes tirées autour de l'indice, écart type mesuré par ligne, buts selon le taux de chaque joueur) ; on garde le dispositif qui rapporte le plus de points. **+0,06 pt par match** face au choix par somme d'indices. Testé sans gain mesurable (+0,01, dans le bruit) : choisir aussi les joueurs selon le risque ou le taux de buts, et le capitaine par simulation.

Mode tournoi (18/12/2026, `SIM_MODE=tournoi`) : égalités de duel à l'attaque, nul départagé à la moyenne sans bonus défense (§10). En élimination directe, le dispositif par simulation qualifie **51,7 %** des fois contre 50 % pour le choix par somme. Optimiser pour le tournoi plutôt que pour la ligue ne change rien de mesurable (51,6 %) contre un adversaire type : l'effet favori / outsider demande de connaître l'adversaire réel du tour.

Effectif de tournoi (18/12/2026, test `effectif_tournoi`, 368 matchs à élimination sur la saison en cours des 4 championnats et la fin de la saison passée, J20 et après, la seule partie gardée dans le JSON) : construire les 18 joueurs sur l'indice du prochain match × la probabilité de jouer, plutôt que sur la valeur saison, change 6 joueurs sur 18 mais ne qualifie pas plus souvent de façon mesurable (+1,1 ± 2,8 %). Miser sur les stars (valeur au carré) non plus. On garde la valeur saison. En tournoi, les seuils de changements tactiques et la pénalité de risque actuels restent les meilleurs. Sans changements tactiques, on perd 7 points de qualification.

Taille d'effectif en ligue (18/12/2026, test `taille_effectif`, 13 200 matchs) : 18 joueurs achetés au mercato, plus des remplaçants pris dans les joueurs restants. Avec 20 joueurs (1 D et 1 M de plus), +0,017 ± 0,009 pt par match et 0,34 Rotaldo par journée au lieu de 0,46. Au-delà, plus de gain mesurable (22 : +0,013 ; 24 : +0,003). Le plan d'enchères vise donc 20 joueurs : le minimum légal plus 1 D et 1 M, choisis par le sac à dos comme les autres (valeur au prix estimé). L'estimation des prix suppose toujours que les autres managers en achètent 18.

Reste à régler avec la simulation :
- jouer contre le vrai adversaire : en Tournoi, il est connu 1 h avant le tour (`/tournament/{id}/coach`, à relever avec un jeton pendant un tour) ; en ligue, via la synchro des ligues ;
- l'écart type des notes propre à chaque joueur (régularité), au lieu de celui de sa ligne ;
- la composition et l'ordre du banc ;
- les atouts (pas encore simulés) ;

## 2. Ensuite

- Synchro MPG : les tournois sont importés (`mpg.rs`). Reste les **ligues**. Ce qu'on sait (18/12/2026) :
  - tuile `type: "league"` du tableau de bord (`leagueId`, `championshipId`, `status`) ; `GET /league/{id}` donne `divisionsIds` de la saison en cours et `divisions.{n}.usersIds` ; `GET /user` donne l'id MPG du compte ;
  - `GET /division/{id}` : `usersTeams` (utilisateur → équipe), `liveState`, `mercatoState` ; `GET /teams/division/{id}` : effectif de chaque équipe (`squad` par `mpg_championship_player_{k}`, prix payé) et budget restant ;
  - `GET /division/{id}/game-week/{n}/matches` : compos finales, notes, buts, atouts utilisés, score ;
  - la ligue de Thomas (Ligue 1+, saison 2) n'a pas encore de division : son mercato doit démarrer le 02/01/2027. À reprendre à ce moment-là, avec `/division/{id}/coach` (stock d'atouts, adversaire) qui répond 403 hors saison.
- Atouts : conseillés dans la Compo avec une heuristique. À régler par la simulation (atout selon le stock et l'adversaire).
- Mode Expert : ventes à la cote et achats au mercato quotidien (§9).
