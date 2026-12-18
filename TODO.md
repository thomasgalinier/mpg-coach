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

- Synchro MPG : les tournois sont importés (`mpg.rs`). Reste les **ligues** (`GET /division/{id}/coach`, `GET /team/division/{id}`, à relever sur un compte qui a une ligue en cours : le tableau de bord de Thomas n'en avait pas le 18/12/2026), puis le **stock d'atouts** et l'adversaire de la journée.
- Changements tactiques et atouts : conseillés dans la Compo avec une heuristique. À régler par la simulation (seuils, atout selon le stock et l'adversaire).
- Mode Expert : ventes à la cote et achats au mercato quotidien (§9).
