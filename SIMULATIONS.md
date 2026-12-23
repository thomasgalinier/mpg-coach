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
| Prix estimé | `optimizer.rs` (`estimate_prices`, `price_law`, `bid_for`, `Style::target`) | mise qui gagne le joueur avec la chance visée du style (prudent 0,5, équilibre 0,6, agressif 0,7 ; §2.8), d'après la loi de prix MPG Stats de la taille de ligue et la pression des autres managers ; mélangée à l'historique de ventes de la ligue. Sans prix MPG Stats : cote × ratio de marché (`market_ratio`, mélangé à `auctionAvg`) × marge selon le nombre de managers (`Style::margin`, §2.7) |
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

Revu le 23/12/2026 sur les saisons 2024 et 2025 de l'API MPG (test `mercato`, marché `MANAGERS`, 4 tirages, 5 280 matchs par stratégie), après les bilans des vrais mercatos (attaque en retrait dans les 3 ligues). Écart en pt/match contre l'app (± 2 σ) :

| Stratégie | 2024, 6 managers | 2024, 10 | 2025, 6 | 2025, 10 |
|---|---|---|---|---|
| 1 buteur imposé (cote ≥ 30), mise normale | +0,007 ± 0,004 | +0,010 ± 0,005 | +0,001 ± 0,002 | 0,000 |
| 1 buteur imposé, mise × 1,3 | −0,001 ± 0,011 | +0,006 ± 0,016 | +0,004 ± 0,011 | −0,017 ± 0,014 |
| 1 buteur imposé, mise × 1,6 | −0,014 ± 0,015 | −0,020 ± 0,020 | +0,010 ± 0,016 | −0,027 ± 0,019 |
| 2 buteurs imposés (cote ≥ 25), mise × 1,3 | +0,008 ± 0,017 | +0,006 ± 0,021 | −0,007 ± 0,023 | −0,017 ± 0,023 |
| Aucune cote > 30 | −0,119 | −0,100 | −0,061 | −0,046 |

Même conclusion : surpayer un buteur vedette ne rapporte rien (l'app en prend déjà un quand il est rentable : imposer le meilleur sans surpayer ne change presque rien), s'en priver coûte 0,05 à 0,12. Pas de changement de code.

### 2.6 Marché « tout ou rien » et stars à la loterie (21/12/2026, 12 tirages × 2 graines, 5 280 matchs par stratégie)
Vrais mercatos (`mercato_log`, LS et LIGA) : 50 à 60 % des joueurs vendus au 1er tour partent **à la cote**, stars comprises en LS (Yamal 39, Raphinha 50, Haaland 46). Les autres partent à cote × 1,15 (cote < 20), × 1,4 (20 à 29), × 1,45 (30 et plus), σ log 0,2. Modèle de marché d'alors (`FREE`, `TAKEN`, remplacé par `MANAGERS` au §2.7) : les autres prennent `TAKEN` joueurs au 1er tour (grosses cotes surtout, perdus pour le rachat), une part `FREE` à la cote, le reste disputé.
Écart en pt/match contre l'app (estimation × 1,2) :

| Stratégie | tout ou rien (FREE 0,55, TAKEN 126) | tout ou rien (0,45, 160) | ancien modèle (σ 0,45) |
|---|---|---|---|
| 2 stars (cote ≥ 30) misées à la cote + 1 | +0,025 / −0,002 | −0,046 / −0,027 | −0,121 / −0,120 |
| estimation × 1,15 | +0,077 / +0,057 | +0,057 / +0,051 | +0,003 / 0,000 |
| estimation × 1,1 | +0,114 / +0,097 | +0,095 / +0,095 | −0,009 / −0,033 |
| estimation × 1,1 + 2 stars à la loterie | +0,053 / +0,042 | −0,014 / −0,013 | −0,146 / −0,137 |
| estimation × 1,0 | +0,172 / +0,143 | +0,116 / +0,115 | −0,063 / −0,077 |

(± 0,023 à 0,033 à 2 σ.) Stars à la loterie : rien à gagner, perte nette dans l'ancien modèle. Une star perdue laisse un trou que le rachat comble mal. Pas de code. La marge, elle, gagne à baisser si le marché est vraiment « tout ou rien » : × 1,15 ne perd dans aucun modèle, × 1,1 gagne +0,1 en tout ou rien et perd 0,01 à 0,03 dans l'ancien. Limite : l'estimation du simulateur est cote × ratio de ligne, sans `auctionAvg` ni les autres managers.

### 2.7 Marge selon le nombre de managers (21/12/2026, 12 tirages × 2 graines par taille de ligue)
Modèle de marché du test `mercato` avec `MANAGERS` : chacun des autres managers vise 15 joueurs au 1er tour (2 G, 5 D, 5 M, 3 A ; les meilleures cotes à ses yeux, bruit `PNOISE` 0,4) et mise la cote une fois sur deux (`Q` 0,55), sinon cote × e^(0,1 + 0,2 z). Prix = la plus grosse mise ; joueur visé = perdu pour le rachat. Calage sur les vrais mercatos (`CALIB=1`) : à 6 managers, 68 / 51 / 25 % des vendus à la cote (cote < 20 / 20 à 29 / 30 et plus), contre 63 / 67 / 17 % au Mercato express (hors mes achats) ; prix disputés médians 1,28 / 1,29 / 1,33, contre 1,12 / 1,36 / 1,48.
Écart en pt/match contre l'estimation × 1,2 (2 graines) :

| Managers | × 0,9 | × 1,0 | × 1,05 | × 1,1 | × 1,15 | × 1,3 | 2 stars à la loterie |
|---|---|---|---|---|---|---|---|
| 2 | +0,27 | +0,24 | +0,21 | +0,15 | | | |
| 4 | +0,21 | +0,21 | +0,19 | +0,12 à +0,15 | +0,07 | −0,17 | 0,00 / +0,04 |
| 6 | +0,15 | +0,17 | +0,16 | +0,10 à +0,14 | +0,06 à +0,09 | −0,17 | −0,08 / −0,05 |
| 8 | +0,09 | +0,13 | +0,13 | +0,10 | +0,07 | −0,17 | −0,11 |
| 10 | +0,07 | +0,11 | +0,11 | +0,08 à +0,10 | +0,06 | −0,14 | −0,17 |

(± 0,03 à 2 σ.) Moins il y a de managers, plus de joueurs partent à la cote, plus la marge doit être basse. Livré : `Style::margin(managers)` = 0,875 + 0,0175 × managers (0,91 à 2, 0,98 à 6, 1,05 à 10), prudent − 0,1, agressif + 0,1. L'estimation de l'app (avec `auctionAvg`) vaut 0,96 fois celle du simulateur (cote × ratio de ligne) sur les joueurs des vrais mercatos : les marges se transposent. Stars à la loterie : de pire en pire quand la ligue grossit.
Limites : 2 ligues pour caler le marché ; tours 2 et suivants non simulés (le rachat se fait à la cote parmi les joueurs restants) ; les vrais managers ne choisissent pas qu'à la cote.

### 2.8 Mises par chance de gagner, sur les prix MPG Stats (21/12/2026, 12 tirages × 2 graines par taille)
MPG Stats publie, par joueur et par taille de ligue (6, 8, 10), les prix payés sur 6 semaines dans des milliers de ligues (quantiles, minimum, maximum) et le taux d'achat au tour 1 (champ `a` du JSON des championnats). Contrôle sur nos vrais mercatos (prix des autres au 1er tour) : 56 % sous la médiane des ligues de 6, 85 % sous le Q3, 94 % sous le 90e centile au Mercato express ; 47 / 72 / 87 % en Ligue des ratés (ligues de 10). Sur les 18 mises du 1er tour du Mercato express, la chance de gagner prévue (1 − taux d'achat × part des prix au-dessus de la mise) annonçait 15,1 enchères gagnées : 16 en vrai.
Marché `MARKET=mpgstats` du test `mercato` : un autre manager veut le joueur avec la chance du taux d'achat au tour 1, à un prix tiré dans sa loi ; un joueur voulu est perdu pour le rachat, les autres restent à la cote. Stratégies `cible` (11e champ de `STRATS`) : la mise qui gagne avec cette chance (`bid_for`, comme l'app).
Écart en pt/match contre la marge selon les managers (§2.7), graines 1 / 2 :

| Managers | cible 0,4 | 0,5 | 0,6 | 0,65 | 0,7 | 0,8 | médiane × 1,0 | médiane × 1,15 |
|---|---|---|---|---|---|---|---|---|
| 4 | −0,01 / +0,01 | +0,04 / +0,04 | +0,04 / +0,05 | +0,05 / +0,03 | +0,03 / −0,01 | −0,10 / −0,12 | −0,05 | −0,22 |
| 6 | +0,04 / +0,02 | +0,05 / +0,02 | +0,03 / +0,03 | +0,01 / 0,00 | −0,02 / −0,04 | −0,16 / −0,17 | −0,06 | −0,24 |
| 8 | +0,02 / +0,01 | +0,02 / +0,05 | +0,01 / +0,04 | −0,02 / 0,00 | −0,06 / −0,04 | −0,17 / −0,18 | −0,06 | −0,21 |
| 10 | +0,06 / +0,04 | +0,08 / +0,05 | +0,05 / +0,04 | +0,03 / +0,03 | −0,01 / +0,01 | −0,13 / −0,13 | −0,06 | −0,19 |

(± 0,02 à 0,04 à 2 σ.) Viser 0,5 à 0,6 fait le mieux à toutes les tailles ; viser haut surpaie les joueurs disputés. Livré : prudent 0,5, équilibre 0,6, agressif 0,7 (`Style::target`), la marge ne sert plus que de repli pour les joueurs sans prix MPG Stats.
Dans l'ancien marché fait main (§2.7), les mêmes cibles perdent (−0,03 à −0,47) : il fait payer les joueurs disputés bien moins cher que les vrais prix MPG Stats. On retient le marché MPG Stats, contrôlé sur les vrais mercatos ci-dessus.
Limites : les autres managers sont indépendants entre eux et sans contrainte de budget ; une enchère perdue se rattrape à la cote parmi les joueurs restants (vrai en Ligue des ratés, faux au tour 2 du Mercato express) ; prix de décembre appliqués à un mercato de la 5e journée.

### 2.10 Remplaçants et prix dans le sac à dos du mercato (22/12/2026, test `mercato`, `MARKET=mpgstats`, 24 tirages)
Le mercato L1 (§5.3) a montré un 2e gardien payé 32 M€ : le sac à dos comptait chaque joueur à sa pleine valeur, titulaire ou non. Désormais il choisit aussi les titulaires (1 G, 3 à 5 D, 3 à 5 M, 1 à 3 A, 10 de champ) et un remplaçant ne compte que pour une part de sa valeur (`bench_weight`). Un bonus par M€ de prix (`cost_bonus`) fait aussi peser l'avis du marché.

Correction du banc d'essai au passage : les cotes et les lois de prix étaient celles d'aujourd'hui, qui reflètent les journées rejouées. Elles sont maintenant ramenées au coup d'envoi de la journée de départ (historique `rh` du JSON MPG Stats ; presque toutes les cotes ont changé depuis la J5). Les résultats des §2.4 à 2.8 ont été mesurés avant cette correction.

Écart en pt/match contre l'app d'avant (remplaçants à pleine valeur, départage 0,0005 par M€), graines 4 / 5 :

| Managers | banc 0,3 seul | banc 0,3 + prix 0,005 | banc 0,15 + prix 0,01 | banc 0 + prix 0,01 |
|---|---|---|---|---|
| 6 | −0,01 | +0,10 / +0,11 | **+0,17 / +0,19** | +0,23 / +0,26 |
| 8 | −0,01 | +0,09 / +0,10 | **+0,16 / +0,17** | +0,13 / +0,13 |
| 10 | −0,01 | +0,07 / +0,06 | **+0,12 / +0,12** | −0,01 / +0,02 |

(± 0,02 à 2 σ ; banc = part de valeur d'un remplaçant de champ, le 2e gardien en garde un tiers.) Sans bruit sur notre valeur (`VALNOISE=0`), banc 0,15 + prix 0,01 fait encore +0,13 (6 managers) et +0,21 (10) ; le prix seul ne fait plus rien, et le banc seul à 0,3 perd 0,08. **Retiré le 22/12/2026** : le test sur plusieurs tours (`mercato_tours`, ci-dessous) ne le confirme pas. Livré un temps dans `plan_bids` : remplaçant de champ 0,15, 2e gardien 0,05, bonus 0,01 par M€ ; le surplus est réparti selon la même valeur comptée, et les joueurs déjà achetés prennent leur place de titulaire. Le sac à dos du tournoi n'a pas changé (non testé).
Limites : marché MPG Stats simulé, un seul tour suivi d'un rachat à la cote ; lois de prix mises à l'échelle de la cote d'époque, pas observées à cette date.

### 2.11 Mercato complet sur plusieurs tours (22/12/2026, test `mercato_tours`, 1 200 mercatos par taille)
Tours d'enchères à l'aveugle jusqu'à ce que tout le monde ait son effectif, puis saison contre chacun des autres managers. Notre équipe suit `plan_bids` à chaque tour (prix payés, budget des autres). Les autres : meilleures cotes (bruitées) de leurs postes ; tour 1 = mise tirée dans la loi de prix MPG Stats, ensuite reste par place × cote / cote moyenne visée ; 20 % misent la cote.

Écart en pt/match contre « remplaçants 0,15 + prix 0,01 » (± 2 σ par mercato) :

| Managers | pleine valeur (avant) | banc 0,3 + prix 0,005 | banc 0 + prix 0,01 | Prudent | Agressif |
|---|---|---|---|---|---|
| 6 | +0,01 ± 0,01 | −0,03 | +0,02 | +0,04 | −0,06 |
| 8 | **+0,05** ± 0,02 | −0,01 | −0,05 | −0,07 | −0,06 |
| 10 | **+0,06** ± 0,01 | −0,02 | −0,07 | +0,03 | −0,03 |

Contredit le test à un tour (§2.10). Le comportement des autres managers après le tour 1 est inventé et le classement en dépend (Prudent gagne à 6 et 10, perd à 8) : retour à la pleine valeur, à trancher sur les vrais mercatos. Seul point constant : Agressif perd.

### 2.12 Effectif de tournoi : remplaçants, doublure du gardien, saisons passées (22/12/2026, test `effectif_tournoi`)
Données : saisons 2024-2025 et 2025-2026 complètes de l'API MPG (fiches joueur : note, buts, CSC, minutes par match, cote à chaque journée), converties au format MPG Stats par `api/scripts/mpg_hist.py` ; plus la saison en cours (MPG Stats). `SAISON=1`, cotes au coup d'envoi de la journée. Biais : seuls les joueurs encore dans un des 4 championnats aujourd'hui (270 à 440 par saison au lieu d'environ 500).

Qualification contre 500 adversaires types, écart à l'effectif « pleine valeur » :

| Variante | 2024 (420 matchs) | 2025 (480) | 2026 en cours (128) |
|---|---|---|---|
| banc 0,3 | −2,3 ± 3,1 % | −2,4 ± 3,1 % | +8,2 ± 5,1 % |
| banc 0,15 | −3,8 | −3,8 | +9,3 |
| banc 0 | −6,9 | −6,1 | +11,1 |
| prix 0,01 | 0 | 0 | 0 |
| doublure du gardien seule | +0,6 ± 1,3 | +0,5 ± 0,5 | 0 |
| joueurs ≥ 50 % des matchs + doublure | +3,9 ± 2,1 | +2,1 ± 1,7 | +1,1 ± 1,5 |
| **joueurs ≥ 70 % + doublure (livré)** | **+6,3 ± 2,9** | **+4,1 ± 2,6** | +0,3 ± 2,6 |
| joueurs ≥ 80 % + doublure | +5,4 | +3,8 | +0,5 |
| joueurs ≥ 90 % + doublure | 0,0 | +2,5 | +1,6 |

Le banc réduit, qui gagnait sur les 128 matchs de la saison en cours, perd sur les deux saisons complètes : c'était du bruit. Livré (`tournament_squad`) : pleine valeur, joueurs de champ qui jouent au moins 70 % des matchs de leur club (sinon sans la règle si le budget ne passe pas), 2e gardien = doublure du titulaire.

### 2.13 Poids de l'indice revus sur trois saisons (23/12/2026, `backtest` puis `simulation` avec `WAVE_SPEC`)
Le `backtest` (corrélation indice / note du match suivant) préfère, sur 2024, 2025 et la saison en cours, un contexte de match à 1,0 (au lieu de 0,5) et 2 matchs fictifs de saison passée (au lieu de 8) : corrélation 0,176 → 0,205, 0,156 → 0,180, 0,186 → 0,212. Mais en matchs entiers (pt/match contre l'app, ± 2 σ) :

| Variante | 2024 (39 600 matchs) | 2025 (39 600) | Saison en cours (13 200) |
|---|---|---|---|
| contexte 1 | −0,003 ± 0,004 | −0,002 ± 0,004 | −0,010 ± 0,008 |
| prior 2 | −0,002 ± 0,003 | −0,004 ± 0,003 | −0,003 ± 0,005 |
| contexte 1 + prior 2 | −0,006 ± 0,004 | −0,006 ± 0,004 | −0,011 ± 0,008 |
| + saison passée à poids 3 | −0,006 ± 0,004 | −0,008 ± 0,004 | −0,015 ± 0,008 |

Mieux prédire la note moyenne ne fait pas gagner de points (la compo se joue sur les écarts entre titulaires d'une même équipe, et l'indice actuel garde plus de régularité). `DEFAULT_WEIGHTS` inchangé. La probabilité de jouer de l'app égale la meilleure variante simple sur 2024 et 2025 (Brier 0,179 / 0,182) et la bat nettement sur la saison en cours (0,148, absences annoncées). Limite : les saisons passées n'ont ni absences annoncées ni joueurs partis (1,7 Rotaldo par équipe et par journée, contre 0,3).

### 2.9 Atouts (21/12/2026, `simulation` avec ATOUTS=1, 13 200 matchs, vraies notes des 4 championnats)
Même compo que la référence, plus un atout, contre la référence sans atout (gain ± 2 σ) :

| Atout | pts/match | Victoires |
|---|---|---|
| Zahia (+0,5 aux 11 titulaires, gardien compris) | **+0,308 ± 0,013** | 40,8 → 51,5 % |
| Cheat code (−0,5 aux 10 joueurs de champ adverses) | +0,226 ± 0,011 | 48,4 % |
| Suarez (−1 au gardien adverse) | +0,135 ± 0,009 | 45,5 % |
| McDo+ (+1 au titulaire le plus sûr de jouer, ancienne cible) | +0,059 ± 0,005 | 42,8 % |
| McDo+ sur le meilleur attaquant hors capitaine | +0,031 ± 0,004 | 41,9 % |
| McDo+ sur la cible choisie par simulation (livré le 22/12/2026) | **+0,115 ± 0,008** | 44,8 % |
| Conseillé par la simulation, effectif par effectif (`rank_bonuses`, 400 matchs) | +0,308 ± 0,013 | 51,5 % |

L'ancienne heuristique (gain en points de note) classait Cheat code devant Zahia : −0,08 pt par match quand on suivait son conseil. Le conseil vient désormais de la simulation contre l'adversaire type, effectif par effectif. Sur ces effectifs tirés au mercato, il choisit presque toujours Zahia. Sur un effectif de stars (test `compo_par_simulation`), il préfère Cheat code (+0,22 contre +0,18).
Stock limité (même banc d'essai, 1 200 saisons de 11 journées, un atout conseillé par journée choisie) : le gain prévu varie peu d'une journée à l'autre (0,39 ± 0,07) et ne prédit pas le gain réel (corrélation 0,02). Points gagnés par saison selon la façon de dépenser le stock :

| Stock / journées | Dès les premières journées | Journées au meilleur gain prévu | Au hasard | Après coup (inatteignable) |
|---|---|---|---|---|
| 20 % | 0,60 | 0,58 | 0,62 | 2,76 |
| 33 % | 1,14 | 1,10 | 1,15 | 3,31 |
| 50 % | 1,77 | 1,73 | 1,77 | 3,39 |

Garder ses atouts pour les « bonnes » journées ne rapporte rien contre un adversaire type : on joue le meilleur atout en stock à chaque match, ce qui évite aussi de perdre ceux qui restent en fin de saison. L'écart avec « après coup » ne s'atteint pas non plus en connaissant l'adversaire : même banc d'essai, gain de chaque atout simulé contre le onze prévu de l'adversaire réel du jour (`rank_bonuses` avec `opp`) :
- choix de l'atout : gain réel 0,307 par match contre 0,308 pour « toujours Zahia » ; le meilleur atout après coup ferait 0,408 ;
- moment : gain prévu 0,375 ± 0,067, corrélation avec le réel 0,019. Avec 20 % de stock, jouer aux journées au meilleur gain prévu contre l'adversaire rapporte 0,61 pt par saison, comme dès le début (0,60).

Dans ce banc d'essai, l'adversaire joue exactement la compo prévue par l'app : « onze prévu » et « vraie compo » se confondent, la mesure vaut donc aussi pour la vraie compo adverse. Notre dispositif choisi contre cette compo ne fait pas mieux non plus : +0,002 ± 0,009 pt par match contre la référence, +0,008 ± 0,008 contre l'adversaire type (400 matchs tirés par dispositif).
Le résultat d'un match dépend surtout des notes du week-end, que ni l'effectif ni le onze prévu de l'adversaire ne laissent prévoir. On joue donc le meilleur atout en stock à chaque match. Limites : l'adversaire ne joue pas d'atout (Miroir, Valise non simulés).
Limites : l'adversaire ne joue pas d'atout ; Valise, Miroir, Tonton Pat' et 4-2-4 non simulés.

## 3. Limites
- Prix du mercato simulés par un modèle, pas observés. La marge de 1,2 est calée sur ce modèle.
- Le simulateur testait cote × ratio × 1,2, pas exactement l'ancien estimateur.
- Cotes des JSON de test = celles d'aujourd'hui jusqu'au 22/12/2026 (fuite d'information : presque toutes ont changé depuis la J5) ; depuis, ramenées au coup d'envoi de la journée (§2.10).
- Plan d'enchères non appelé sur le serveur avant le 21/12 ; l'écriture dans `mercato_log` n'a pas encore été observée en conditions réelles.

## 4. Relancer une simulation
```
BACKTEST_DIR=<dossier des JSON> cargo test --release <nom> --ignored --nocapture
```
`mercato` : `STRATS` (une ligne par stratégie : `nom|kD|kM|kA|puissance|marge|estim|plafond cote|nb stars|cote min star|nb stars à la loterie`, champs 17 et 18 : multiple de la mise des stars imposées, stars parmi les attaquants seulement (1)), `DRAFTS`, `SIGMA`, `HYPE`, `VALNOISE`, `SEED`, `MANAGERS`, `PICKS`, `Q`, `MU`, `SIGMA_B`, `PNOISE`, `CALIB` (marché des vrais mercatos, §2.7), `MARKET=mpgstats` (§2.8) ; champs 12 et 13 de `STRATS` : chance visée, multiple de la médiane MPG Stats.
`simulation` : `WAVE_SPEC`, `SEED`, `GOAL_PRIOR`, `SIM_MODE=tournoi`.

## 5. Résultats repris de TODO.md (18-21/12/2026)

### 5.1 Simulation de matchs entiers (18/12/2026)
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

### 5.2 Premiers vrais mercatos et autres managers (21/12/2026)

Premiers chiffres (21/12/2026, `mercato_log` : Ligue des ratés LS terminée, 10 managers, 185 ventes ; Mercato express LIGA au tour 3, 6 managers, 94 ventes). Estimation de base (sans marge) sans biais : prix payé / estimation, médiane 0,99 (LS) et 0,94 (LIGA, mes achats exclus), σ 0,22 à 0,24. Contre les prix gagnants des autres au 1er tour, une marge de 1,2 gagne 86 % (LS) et 83 % (LIGA) des enchères, 1,1 en gagne 63 % et 72 %, 1,3 en gagne 93 % et 89 %. On paie alors 27 % à 39 % au-dessus du prix gagnant. LS : la moitié des joueurs partent à la cote, et à partir du tour 3 tout part à la cote (budgets vidés). LIGA : au tour 2, les prix montent (1,67 × cote, beaucoup de budget restant à 6) et nos 2 mises à 1,44 × l'estimation ont perdu. Les stars sont sous-estimées (Mbappé 125 pour 80 estimés, attaquants LIGA 1,18 × l'estimation). Marge 1,2 gardée ce jour-là, puis remplacée par la marge selon le nombre de managers (point 3) : 2 ligues seulement, et les deux tendances (prix à la cote en fin de mercato LS, prix qui montent au tour 2 LIGA) se contredisent. Livré le 21/12 : à partir du 2e tour, l'estimation tient compte des autres managers (`rivals_from`, `rival_pressure`, `rival_ceiling` dans optimizer.rs). Un manager actif mise à peu près son reste par place à remplir × cote/20 (borné à 0,6 à 1,5) ; un manager qui a tout payé à la cote est passif et ignoré ; on ne mise jamais plus que ce que le plus riche peut payer. Tour 2 LIGA, 15 ventes disputées : prix / estimation 1,64 → 1,00, marge 1,2 gagnante 1 fois → 11 fois. Calé sur une seule ligue : à revérifier à chaque mercato (référence 20, détection des passifs).

### 5.3 Mercato Ligue 1+ (L1, 6 managers, 18 joueurs max, 22/12/2026)

Suivi en équilibre au tour 1, agressif aux tours 2 et 3. Effectif final : 18 joueurs pour 499 M€ (1,68 × la cote), onze type (4-4-2, meilleures notes) 5,68 de moyenne, 2e ex aequo derrière TFC (6,00) ; 13 buts pour les 2 meilleurs attaquants, contre 23 chez Olympique.
- Ligue chaude : 59 % des prix des autres au-dessus de la médiane MPG Stats et 27 % au-dessus du 90e centile au tour 1 (attendu 50 % et 10 %), attaquants 13 sur 15 au-dessus de la médiane. LS (30 %) et LIGA (42 %) étaient plus calmes : en moyenne sur les 3 ligues, les prix MPG Stats sont justes, l'écart vient de la ligue. Tour 1 : 9 mises gagnées sur 18 (11,8 prévues). Au tour 2, les attaquants et milieux disputés partent à 50-55 (3 × la cote).
- Les mises suivent bien le plan : à 0,7 de chance visée on aurait gagné 10 mises sur 18, à 0,8 12 sur 18, mais les mises auraient dépassé le budget (619 M€).
- Défaut du sac à dos : chaque joueur vaut sa valeur saison, qu'il soit titulaire ou remplaçant. Le 2e gardien (Selvik, 32 M€ au tour 2, 1,9 × la cote) compte autant que le 1er, alors qu'il ne joue que si le 1er manque ; le surplus est réparti selon la même valeur. Cet argent aurait servi à un attaquant disputé (Archer, perdu à 50 pour une mise de 34).
