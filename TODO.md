# Chantiers

Résultats des simulations et historique des réglages : `SIMULATIONS.md`. Ce fichier ne garde que les tâches ouvertes.

## 1. En continu : boucle mercato

Pas de jalon : on joue le plus de mercatos possible, on analyse après chacun, on améliore.
1. Après chaque tour : vérifier qu'une ligne `kind: "sales"` est arrivée dans `mercato_log` (sinon, voir `docker logs mpg-coach-api-1 | grep synchro`).
2. Après chaque mercato : `python3 api/scripts/mercato_report.py`. Il compare les enchères gagnées prévues aux réelles et les prix des autres aux quantiles MPG Stats. Régler ensuite `Style::target` et l'estimation.
3. Revalider `rival_pressure` (référence 20, détection des passifs) : calé sur 15 ventes d'une seule ligue (LIGA, 6 managers).
4. Vérifier l'estimateur réel contre le modèle simulé (le simulateur testait cote × ratio × 1,2, pas exactement l'estimateur).
5. Remplaçants et bonus de prix (`PLAN_KNAPSACK`) : les tests à un tour et sur plusieurs tours se contredisent (SIMULATIONS §2.10 et 2.11), retour à la pleine valeur. Caler les autres managers de `mercato_tours` sur les vrais mercatos (`mercato_log`), puis retrancher.
7. `rival_pressure` pousse le prix de **tous** les joueurs d'une ligne quand un rival riche y a une place, alors qu'il n'en achètera qu'un (Boxing League, tour 3 : attaquant à cote 9 estimé 28). Repli à la cote si infaisable depuis le 23/12/2026 ; à revoir : appliquer la pression aux seuls joueurs que le rival viserait. Et en dernière place, ne pas garder de réserve.
6. Les §2.4 à 2.8 de `SIMULATIONS.md` ont été mesurés avec les cotes d'aujourd'hui (fuite) : relancer la cible des mises (`Style::target`) et la taille d'effectif avec les cotes d'époque.

## 2. Synchro MPG, une fois la saison lancée

- `GET /division/{id}/game-week/{n}/matches` : compos finales, notes, buts, atouts utilisés, score.
- `/division/{id}/coach` (403 hors saison) : adversaire réel, et atouts déjà joués (le stock de départ vient de `gameSettings.bonusesRules` depuis le 22/12/2026, mais n'est pas décompté).
- Tournoi : adversaire connu 1 h avant le tour (`/tournament/{id}/coach`, à relever avec un jeton pendant un tour).
- Ligue 1+ et Ligue ain : pas encore de mercato (21/12/2026).

## 3. Fonctions

- **Atouts** : Zahia, Cheat code, Suarez et McDo+ (cible par simulation) simulés et classés en points par match (`SIMULATIONS.md` §2.9). Reste :
  - Valise (cible : le joueur adverse le plus menaçant en but MPG), Miroir, Tonton Pat', 4-2-4 : demandent l'adversaire réel ou son atout ;
- **Saisons passées de l'API MPG** (`api/scripts/mpg_hist.py`, §2.12) : rejouer les autres réglages dessus (poids de l'indice, mercato), et ajouter les joueurs partis depuis (feuilles de match `championship-match/{id}`).
- **Jouer contre le vrai adversaire** : en ligue, choisir le dispositif ou l'atout contre la compo adverse ne rapporte rien (`SIMULATIONS.md` §2.9). Reste l'effet favori / outsider en Tournoi (élimination directe), pas mesuré.
- **Mode Expert** : ventes à la cote et achats au mercato quotidien (REGLES §9). Piste : prévision de cote MPG Stats (`rp`, `rpu`, `rpd`).

## 4. Pistes à gain attendu faible

- Composition et ordre du banc.
- Écart type des notes propre à chaque joueur (régularité), au lieu de celui de sa ligne.
- Réglage conjoint validé entre championnats.
- `player/auctions/{id}.json` (MPG Stats, prix par tour et par taille) pour les tours 2 et suivants.

## Repères

- Banc d'essai (tests ignorés de `tests.rs`) : `simulation` (`WAVE_SPEC`, `SEED`, `GOAL_PRIOR`, `SIM_MODE=tournoi`), `mercato` (`STRATS`, `DRAFTS`, `SIGMA`, `HYPE`, `VALNOISE`), `prix_ls` (fichiers dans `bt/`, absents du dépôt). Détail : `SIMULATIONS.md` §4.
- Synchro auto du mercato : `mercato_sync` (main.rs), toutes les 5 min, 2 min à 3 h après un tour. Sauvegarde avant ce code sur le VPS : `/root/backups/mpg-coach-api-src-2026-12-21-avant-synchro-auto`.
