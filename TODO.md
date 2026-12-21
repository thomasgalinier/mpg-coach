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

- Synchro MPG : tournois et **mercato des ligues** importés (`mpg.rs`, 21/12/2026) : draft (tour, mes achats, ceux des autres avec leur prix) et effectif de ligue, vérifiés sur la Ligue des ratés (tour 3 : 20 achats à moi, 119 aux autres) et le Mercato express (tour 1, vide). Reste, une fois la saison lancée :
  - `GET /division/{id}/game-week/{n}/matches` : compos finales, notes, buts, atouts utilisés, score ;
  - `/division/{id}/coach` (stock d'atouts, adversaire réel) : répond 403 hors saison, à brancher pour jouer contre le vrai adversaire et lire le stock d'atouts au lieu de le saisir ;
  - Ligue 1+ et Ligue ain : pas encore de mercato (21/12/2026).
- Atouts : conseillés dans la Compo avec une heuristique. À régler par la simulation (atout selon le stock et l'adversaire).
- Mode Expert : ventes à la cote et achats au mercato quotidien (§9).


## 3. Réglages par simulation du 20/12/2026 (livrés)

Buts dans l'indice du prochain match (`Weights.goal_index`, `Scored.goal_edge`) : taux de buts par match × (G 0, D 0, M 1, A 3). 14 100 matchs, 4 championnats : +0,04 pt par match face à l'indice sans buts (+0,030 à poids 1 partout ; plateau à 3 à 4 pour les attaquants ; milieux seuls à poids 2 : −0,023 ; défenseurs : neutre). Gain dans chaque championnat (Liga plus faible, +0,025 ± 0,019), avec 2 autres tirages, et en tournoi (51,0 % de qualification). `sim.rs` retire `goal_edge` pour simuler la note, sinon les attaquants seraient surestimés. Lisser le taux de buts (préfixe de 5 ou 15 matchs) ne sert à rien. Poids saison/forme, contexte, préfixe saison passée, risque (2,2), seuils des changements : déjà au meilleur réglage (aucun ne bat l'actuel). Le poids des buts dans `season_value` (mercato, tournoi) ne change rien de net. Contrôle après livraison : le manager naïf perd de 0,252 pt par match contre l'app (0,23 avant).

Enchères (`Style::margin`, `market_ratio`) : mercato simulé avec des prix de marché (ratio auctionAvg/cote par ligne, bruit 0,3, joueurs « chauds » +30 %). Le plan d'avant perdait 11 enchères sur 20 et laissait 47 crédits inutilisés. Estimation relevée de 20 % : 7 enchères perdues, 21 crédits inutilisés, +0,117 pt par match (± 0,041). Selon le marché : très agité +0,139, dispersé +0,078, calme −0,003 à +0,023. À 1,4 : −0,29 à −0,37 pt si le marché est calme. Marges livrées : prudent 1,1, équilibre 1,2, agressif 1,3. Forme de l'effectif (stars, équilibré) : sans effet net. Limites : prix du mercato simulés par modèle, cotes du JSON de test = celles d'aujourd'hui. L'ancienne prime de « chaleur » par rang est remplacée par `market_ratio` ; `auction_avg` et l'historique de ventes de la ligue restent mélangés. Le simulateur testait cote × ratio × 1,2, pas exactement l'ancien estimateur : à revérifier sur le premier vrai mercato.

Journal des mercatos réels (`mercato_log`, jamais effacé) : à chaque synchro de ligue, une photo des prix payés (`kind: "sales"`, tour, nombre de managers, budget) ; à chaque plan d'enchères, ce qui a été proposé (`kind: "plan"`, estimation et mise de chaque joueur). Reste à faire : un rapport qui compare plan et prix réels (erreur d'estimation, enchères qui auraient gagné, écart type des ratios prix/cote) et règle la marge selon l'agitation observée de la ligue.

Banc d'essai (tests ignorés de `tests.rs`) : `simulation` avec `WAVE_SPEC`, `SEED`, `GOAL_PRIOR` ; `mercato` avec `STRATS`, `DRAFTS`, `SIGMA`, `HYPE`, `VALNOISE` ; `prix_ls` pour rejouer les ventes d'une ligue (fichiers dans `bt/`, absents du dépôt).

### Synchro MPG automatique du mercato (21/12/2026)
Tâche toutes les 5 min (`mercato_sync`, main.rs) : si le prochain tour d une draft est passé depuis 2 min à 3 h,
synchro du compte propriétaire (jeton renouvelé via refresh token). Alimente `mercato_log` (ventes réelles) sans ouvrir l app.
Sauvegarde : /root/backups/mpg-coach-api-src-2026-12-21-avant-synchro-auto
Le code des §3 (buts dans l'indice, marges d'enchères, `mercato_log`, `mercato_sync`) est déployé sur le VPS et commité.

### Boucle mercato (21/12/2026)
Pas de jalon : on joue le plus de mercatos possible, on analyse après chacun, on améliore. `mercato_log` se remplit tout seul (synchro toutes les 5 min après chaque tour, une photo seulement si elle a changé, `mine` sur mes achats).
1. Après chaque tour : vérifier qu'une ligne `kind: "sales"` est arrivée dans `mercato_log` (sinon, voir `docker logs mpg-coach-api-1 | grep synchro`).
2. Après chaque mercato : `python3 api/scripts/mercato_report.py` (estimation, marge, prix par tour), puis régler `Style::margin` et l'estimation.
   Premiers chiffres (21/12/2026, `mercato_log` : Ligue des ratés LS terminée, 10 managers, 185 ventes ; Mercato express LIGA au tour 3, 6 managers, 94 ventes). Estimation de base (sans marge) sans biais : prix payé / estimation, médiane 0,99 (LS) et 0,94 (LIGA, mes achats exclus), σ 0,22 à 0,24. Contre les prix gagnants des autres au 1er tour, une marge de 1,2 gagne 86 % (LS) et 83 % (LIGA) des enchères, 1,1 en gagne 63 % et 72 %, 1,3 en gagne 93 % et 89 %. On paie alors 27 % à 39 % au-dessus du prix gagnant. LS : la moitié des joueurs partent à la cote, et à partir du tour 3 tout part à la cote (budgets vidés). LIGA : au tour 2, les prix montent (1,67 × cote, beaucoup de budget restant à 6) et nos 2 mises à 1,44 × l'estimation ont perdu. Les stars sont sous-estimées (Mbappé 125 pour 80 estimés, attaquants LIGA 1,18 × l'estimation). Marge 1,2 gardée ce jour-là, puis remplacée par la marge selon le nombre de managers (point 3) : 2 ligues seulement, et les deux tendances (prix à la cote en fin de mercato LS, prix qui montent au tour 2 LIGA) se contredisent. Livré le 21/12 : à partir du 2e tour, l'estimation tient compte des autres managers (`rivals_from`, `rival_pressure`, `rival_ceiling` dans optimizer.rs). Un manager actif mise à peu près son reste par place à remplir × cote/20 (borné à 0,6 à 1,5) ; un manager qui a tout payé à la cote est passif et ignoré ; on ne mise jamais plus que ce que le plus riche peut payer. Tour 2 LIGA, 15 ventes disputées : prix / estimation 1,64 → 1,00, marge 1,2 gagnante 1 fois → 11 fois. Calé sur une seule ligue : à revérifier à chaque mercato (référence 20, détection des passifs).
3. Faut-il une star ? Simulé le 21/12 : on ne force pas, on n'évite pas (SIMULATIONS.md §2.5). Stars misées à la cote + 1 « à la loterie » : rien à gagner, même dans un marché où la moitié part à la cote (§2.6). Marge selon le nombre de managers livrée le 21/12 (SIMULATIONS.md §2.7), puis remplacée le même jour par des mises par chance de gagner tirées des prix MPG Stats (prudent 0,5, équilibre 0,6, agressif 0,7 ; §2.8). La marge reste en repli. À chaque mercato, `mercato_report.py` compare les gagnées prévues aux réelles et les prix des autres aux quantiles MPG Stats.
   Pistes MPG Stats non utilisées : `player/auctions/{id}.json` (prix par tour et par taille, saisons passées) pour les tours 2 et suivants ; prévision de cote (`rp`, `rpu`, `rpd`) pour le mode Expert.
4. Pistes non faites, gain attendu faible : atouts, composition et ordre du banc, réglage conjoint validé entre championnats, régularité propre à chaque joueur, adversaire réel.
Explication complète des simulations : `SIMULATIONS.md`.
