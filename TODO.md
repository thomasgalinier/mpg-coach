# Chantiers

Résultats des simulations et historique des réglages : `SIMULATIONS.md`. Ce fichier ne garde que les tâches ouvertes.

## 1. En continu : boucle mercato

Pas de jalon : on joue le plus de mercatos possible, on analyse après chacun, on améliore.
1. Après chaque tour : vérifier qu'une ligne `kind: "sales"` est arrivée dans `mercato_log` (sinon, voir `docker logs mpg-coach-api-1 | grep synchro`).
2. Après chaque mercato : `python3 api/scripts/mercato_report.py`. Il compare les enchères gagnées prévues aux réelles et les prix des autres aux quantiles MPG Stats. Régler ensuite `Style::target` et l'estimation.
3. Revalider `rival_pressure` (référence 20, détection des passifs) : calé sur 15 ventes d'une seule ligue (LIGA, 6 managers).
4. Vérifier l'estimateur réel contre le modèle simulé (le simulateur testait cote × ratio × 1,2, pas exactement l'estimateur).

## 2. Petit et rapide

- `SIMULATIONS.md` §1 : la ligne « Prix estimé » cite encore les marges 1,1 / 1,2 / 1,3, remplacées par les mises par chance de gagner (§2.8).

## 3. Synchro MPG, une fois la saison lancée

- `GET /division/{id}/game-week/{n}/matches` : compos finales, notes, buts, atouts utilisés, score.
- `/division/{id}/coach` (403 hors saison) : stock d'atouts (au lieu de le saisir) et adversaire réel.
- Tournoi : adversaire connu 1 h avant le tour (`/tournament/{id}/coach`, à relever avec un jeton pendant un tour).
- Ligue 1+ et Ligue ain : pas encore de mercato (21/12/2026).

## 4. Fonctions

- **Atouts** : Zahia, Cheat code, Suarez et McDo+ simulés et classés en points par match (21/12/2026, `SIMULATIONS.md` §2.9). Reste :
  - moment de jouer et choix selon l'adversaire : mesurés, rien à gagner, même avec la vraie compo adverse (`SIMULATIONS.md` §2.9) ;
  - Valise (cible : le joueur adverse le plus menaçant en but MPG), Miroir, Tonton Pat', 4-2-4 : demandent l'adversaire réel ou son atout ;
  - cible de McDo+ : aujourd'hui le titulaire le plus sûr de jouer ; tester l'attaquant le plus proche d'un but MPG.
- **Jouer contre le vrai adversaire** : en ligue, choisir le dispositif ou l'atout contre la compo adverse ne rapporte rien (`SIMULATIONS.md` §2.9). Reste l'effet favori / outsider en Tournoi (élimination directe), pas mesuré.
- **Mode Expert** : ventes à la cote et achats au mercato quotidien (REGLES §9). Piste : prévision de cote MPG Stats (`rp`, `rpu`, `rpd`).

## 5. Pistes à gain attendu faible

- Composition et ordre du banc.
- Écart type des notes propre à chaque joueur (régularité), au lieu de celui de sa ligne.
- Réglage conjoint validé entre championnats.
- `player/auctions/{id}.json` (MPG Stats, prix par tour et par taille) pour les tours 2 et suivants.

## Repères

- Banc d'essai (tests ignorés de `tests.rs`) : `simulation` (`WAVE_SPEC`, `SEED`, `GOAL_PRIOR`, `SIM_MODE=tournoi`), `mercato` (`STRATS`, `DRAFTS`, `SIGMA`, `HYPE`, `VALNOISE`), `prix_ls` (fichiers dans `bt/`, absents du dépôt). Détail : `SIMULATIONS.md` §4.
- Synchro auto du mercato : `mercato_sync` (main.rs), toutes les 5 min, 2 min à 3 h après un tour. Sauvegarde avant ce code sur le VPS : `/root/backups/mpg-coach-api-src-2026-12-21-avant-synchro-auto`.
