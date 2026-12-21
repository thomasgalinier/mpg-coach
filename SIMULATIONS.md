# Algo mpg-coach et simulations (20-21/12/2026)

Ce fichier explique comment l'algo choisit l'équipe et les enchères, et ce que chaque simulation a montré.
Les chiffres viennent d'un simulateur de match MPG (`api/src/sim.rs`) et de données publiques de MPG Stats ; ils n'ont pas
encore été confirmés par un vrai mercato (voir « Limites »).

## 1. Comment l'algo décide

| Étape | Fichier | Rôle |
|---|---|---|
| Indice du prochain match | `scoring.rs` (`next_index`) | note moyenne lissée (saison + forme) + bonus du calendrier + **bonus de buts** (`goal_index` par ligne : G 0, D 0, M 1, A 3 × taux de buts) |
| Valeur saison | `scoring.rs` (`season_value`) | sert au mercato et au tournoi : ce qu'un joueur rapportera sur la durée |
| Effectif | `optimizer.rs` (`optimize_squad`) | sac à dos en PLNE : maximise la valeur sous budget, postes et clubs |
| Prix estimé | `optimizer.rs` (`estimate_prices`, `market_ratio`, `Style::margin`) | cote × ratio de marché (G 1,07, D 1,10, M 1,12, A 1,28 ; ×1,1 si cote ≥ 30, ×1,3 si ≥ 40) × marge du style (prudent 1,1, équilibre 1,2, agressif 1,3), mélangé à `auctionAvg` et à l'historique de ventes de la ligue |
| Plan d'enchères | `optimizer.rs` (`plan_bids`) | enchères sur l'effectif optimal, surplus réparti selon la valeur ; recalcul à chaque tour avec les achats déjà faits |
| Compo | `optimizer.rs` (`best_lineup`, `best_formation_sim`, `tactical_subs`) | meilleure formation par simulation, pénalité de risque 2,2, remplacements tactiques |
| Journal | `db.rs` (`record`), collection `mercato_log` | prix réels et plans, jamais effacé |
| Synchro auto | `main.rs` (`mercato_sync`) | toutes les 5 min : synchro du compte 2 min à 3 h après un tour de mercato |

## 2. Simulations réalisées

Outils : tests ignorés de `api/src/tests.rs` (`simulation`, `effectif_tournoi`, `taille_effectif`, `mercato`, `prix_ls`, `backtest`).
Données : JSON `backend.mpgstats.fr/leagues/{Ligue-1,Premier-League,Liga,Serie-A}.json` (cotes d'aujourd'hui, donc fuite légère)
et `auctionAvg` (~5 000 joueurs, 7 championnats) pour les prix de marché.

### 2.1 Estimateur de prix sur des ventes réelles
88 ventes de la « Ligue des ratés » : l'ancien estimateur ne battait pas « prix = cote » (erreur 4,40 à 5,17 contre 4,22). Les prix n'ont jamais été sous la cote. Ligue peu représentative : le réglage ne s'appuie pas sur elle.

### 2.2 Compo : buts dans l'indice (14 100 matchs, 4 championnats)
- Poids 1 partout : +0,030 pt/match. Attaquants 3-4, milieux 0-1, défenseurs 0 : **+0,045**.
- Défenseurs : neutre. Milieux seuls à ×2 : −0,023.
- Par championnat (A3 M1 D0) : L1 +0,085, PL +0,046, Liga +0,025 (± 0,019), SA +0,065 ; autres tirages +0,039 et +0,041.
- Tournoi : 51,0 % de qualification contre 50 %.
- Lisser le taux de buts (préfixe de 5 ou 15 matchs) : aucun intérêt.
- Déjà au meilleur réglage, aucun changement ne bat l'actuel : poids saison/forme, contexte, préfixe saison passée, risque 2,2, seuils des changements.
- Contrôle : un manager « naïf » perd 0,25 pt/match contre l'app.

### 2.3 Valeur saison (mercato / tournoi)
Poids des buts dans `season_value` : sans effet net sur la qualification (380 matchs).

### 2.4 Mercato simulé (10 managers, prix de marché σ 0,3, joueurs « chauds » +30 %)
- Ancien plan : 11 enchères perdues sur 20, 47 crédits inutilisés.
- Estimation ×1,2 : 7,3 perdues, 21 inutilisés, **+0,117 pt/match (± 0,041)**.
- Selon le marché : très agité +0,139, dispersé (σ 0,45) +0,078, calme −0,003 à +0,023. À ×1,4 : −0,29 à −0,37 en marché calme.
- Forme de l'effectif (stars, équilibré) et poids des buts dans la valeur : sans effet net.

### 2.5 Faut-il bâtir l'équipe autour d'une star ? (6 tirages, 2 820 matchs par stratégie)
Écart en pt/match contre l'algo actuel (calme / normal / agité) :

| Stratégie | Calme | Normal | Agité |
|---|---|---|---|
| 1 star imposée (cote ≥ 40) | +0,013 ± 0,009 | 0,000 ± 0,009 | −0,004 ± 0,010 |
| 2 stars imposées | +0,007 ± 0,031 | 0,000 ± 0,028 | −0,057 ± 0,030 |
| Valeur convexe (puissance 1,3) | +0,059 ± 0,032 | +0,007 ± 0,033 | −0,025 ± 0,035 |
| Aucune cote > 40 | −0,118 | −0,155 | −0,143 |
| Aucune cote > 30 | −0,289 | −0,321 | −0,275 |
| Aucune cote > 25 | −0,369 | −0,379 | −0,313 |

Conclusion : l'algo achète déjà les stars rentables ; on ne les force pas (2 stars = trop de budget concentré), mais on ne les évite jamais (perte de 0,12 à 0,38). Pas de changement de code.

## 3. Limites
- Prix du mercato simulés par un modèle, pas observés. La marge de 1,2 est calée sur ce modèle.
- Le simulateur testait cote × ratio × 1,2, pas exactement l'ancien estimateur.
- Cotes des JSON de test = celles d'aujourd'hui (fuite d'information légère).
- Plan d'enchères non appelé sur le serveur avant le 21/12 ; l'écriture dans `mercato_log` n'a pas encore été observée en conditions réelles.

## 4. Relancer une simulation
```
BACKTEST_DIR=<dossier des JSON> cargo test --release <nom> --ignored --nocapture
```
`mercato` : `STRATS` (une ligne par stratégie : `nom|kD|kM|kA|puissance|marge|estim|plafond cote|nb stars|cote min star`), `DRAFTS`, `SIGMA`, `HYPE`, `VALNOISE`, `SEED`.
`simulation` : `WAVE_SPEC`, `SEED`, `GOAL_PRIOR`, `SIM_MODE=tournoi`.
