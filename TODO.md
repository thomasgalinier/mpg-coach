# Chantiers

## 1. Simuler des matchs MPG entiers (le gros chantier)

Aujourd'hui, le backtest (`cargo test --release backtest -- --ignored`) mesure des notes isolées et la probabilité de jouer. Il ne dit pas si la compo conseillée **gagne des matchs**.

But : rejouer les journées passées avec les vraies notes, pour une compo donnée et face à un adversaire, en appliquant les règles de `REGLES.md` :
- remplacements automatiques dans l'ordre du banc, −1 par ligne sautée, puis Rotaldos à 2,5 et leurs CSC (§4.1) ;
- bonus défense et capitaine (§2, §6) ;
- buts réels, puis buts MPG par franchissement des lignes, égalités à domicile (§5.2) ;
- arrêt MPG du gardien à 8 ou plus (§5.3).

Ce que ça permettra de régler sur des résultats, et non plus à l'intuition :
- la pénalité de risque de `lineup_score` (`(1 − play_prob) × 2.2`) ;
- le choix du dispositif (aujourd'hui une somme d'indices + bonus défense) ;
- la composition et l'ordre du banc ;
- le choix du capitaine.

Données : les JSON bruts MPG Stats contiennent les notes, minutes, buts et absences de chaque match (`backtest_samples` dans `mpgstats.rs`).
Adversaire : un 11 « moyen » de la ligue, ou des compos tirées au hasard dans les effectifs.

## 2. Ensuite

- Changements tactiques programmés : proposer jusqu'à 6 règles « X remplace Y si note < N » (§4.1).
- Conseil d'atout de la journée selon le stock du manager (§7).
- Mode Expert : ventes à la cote et achats au mercato quotidien (§9).
