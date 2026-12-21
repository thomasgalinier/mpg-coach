# Règles MPG (Mon Petit Gazon), saison 2026/27

Sources :
- **[L1]** article ligue1.com « MPG : Toutes les règles à connaître », publié le 12/07/2026, source principale ;
- **[R]** page « Les règles de Mon Petit Gazon (2026-27) », un guide en une page collé par Thomas, source non officielle.
- **[G]** guides tiers (europarchive.org 10/2025, monpetitcoach.fr non daté, tontontactique.com 2026-27, fcnhisto.fr 02/2026), moins fiables que [L1]. Un point marqué seulement [G] est à confirmer dans l'application.
- **[T]** réponses collées par Thomas le 18/12/2026, vraisemblablement issues d'un assistant IA, **sans accès à l'appli**. Elles priment sur [G] tant qu'elles ne se contredisent pas. Deux réponses [T] successives se contredisent sur le temps de jeu (§3).
Règles officielles : https://mpg.football/rules/league/home (page à consulter en cas de doute).
Les points marqués **[à vérifier]** ne viennent pas de cette source, ou elle est ambiguë.

## 1. Mode Ligue : le mercato

- Ligue de 2, 4, 6, 8 ou 10 équipes.
- Budget : **500 M€**.
- Effectif minimum : **18 joueurs** (2 G, 6 D, 6 M, 4 A). Maximum **30** [G].
- On ne peut pas acheter un joueur sous sa **cote**, qui est la mise minimum [G].
- Enchères secrètes. La plus grosse offre gagne le joueur. Les résultats tombent quand tous les managers ont validé.
- **Au moins 3 tours** pour compléter l'effectif avec les joueurs restants.
- Égalité d'offres : le manager qui a **validé son mercato en premier** gagne.
- Pool : les joueurs du championnat concerné.

## 2. Le match : dispositif et compo

- Chaque journée, duel contre un autre manager de la ligue. On gagne en marquant plus de buts (buts réels + buts MPG).
- **11 titulaires + banc de 7 (dont 1 gardien).**
- Dispositifs : **3-4-3, 3-5-2, 4-3-3, 4-4-2, 4-5-1, 5-3-2, 5-4-1**. Le 4-2-4 n'existe que via le bonus du même nom.
- **Bonus défense** (défenseurs **titulaires** uniquement, jamais les remplaçants qui entrent) :
  - défense à 3 : +0
  - défense à 4 : **+0,5** par défenseur titulaire
  - défense à 5 : **+1** par défenseur titulaire
- En remplacements live, ce sont les défenseurs titulaires **au coup d'envoi du premier match de la journée** qui prennent ce bonus.
- Classement : **victoire 3 pts, nul 1, défaite 0**, départage au **goal-average** [G].
- Un match de ligue peut finir nul. Le départage au niveau du match (moyenne des 11, voir §10) ne sert qu'en élimination directe (Tournoi, Play-offs) [G].
- Les résultats sont disponibles le lendemain du dernier match réel de la journée [G].

## 3. Les notes

- Deux systèmes de notation, choisis par le créateur de la ligue avant le mercato :
  - les **notes MPG**, fondées sur les statistiques **Opta** ;
  - en option, les **notes L'Équipe** [G]. Un joueur qui a joué une mi-temps ou moins reçoit **5**. En cas d'écart entre le papier et le web, c'est le papier qui compte [G].
- Notes MPG :
  - calculées par l'algorithme MPG à partir d'environ 150 statistiques objectives ;
  - selon le **poste réel le jour du match** ;
  - **sur 10, arrondies à 0,5** ;
  - peuvent encore bouger **jusqu'à 7 h après la fin du match** [L1], « environ 8 h » selon [R] ;
  - option payante « Notes live » pour les voir évoluer en direct.
- Ce qui fait monter la note [R] : but, passe décisive, clean sheet (défenseurs et gardien).
- Ce qui la fait baisser [R] : carton, but encaissé (défenseurs et gardien), penalty manqué.
- **Match reporté** : note provisoire de **5**, corrigée quand le match est joué [R].
- **Temps de jeu minimum : aucun seuil** en notes MPG. Une minute jouée donne une note, et le joueur n'est donc jamais « absent ». Seules les notes L'Équipe peuvent laisser un entrant tardif « non noté ».
  - Vérifié sur les données MPG Stats le 18/12/2026 : dans les 4 grands championnats, **toutes** les apparitions de 1 à 9 minutes de la saison 2026/27 sont notées (285 sur 285 en L1, 368 sur 368 en PL, 332 sur 332 en Liga, 318 sur 318 en Serie A). Une réponse [T] annonçait un seuil de 30 minutes : elle est fausse.
  - Pour la compo, seule compte donc la probabilité d'entrer en jeu, que l'app tire du taux de participation, pas du taux de titularisation.

## 4. Les remplacements

Deux modes. Par défaut, **remplacements tactiques**. Le mode **live** doit être activé par le créateur de la ligue, et il ne peut plus être désactivé ensuite. Avec les deux modes activés, chaque manager choisit à chaque match.

### 4.1 Remplacements tactiques (compo figée au coup d'envoi du 1er match de la journée)

Ordre de résolution :

1. **D'abord les changements tactiques programmés**, jusqu'à **6**, jamais sur le gardien. Un guide parle de 5, mais [L1] dit 6. Règle : « le remplaçant X entre à la place du titulaire Y si la note de Y est **strictement** inférieure à N » [G]. N se règle au demi-point (confirmé par Thomas, 18/12/2026).
   - Une fois la condition remplie, le remplaçant entre **même s'il a une note plus basse** que le titulaire.
   - Un titulaire qui a **marqué** mais qui n'atteint pas le seuil sort quand même : **son but ne compte plus**.
   - Le titulaire n'a pas joué et le remplaçant prévu a joué : le remplaçant entre.
   - Le remplaçant prévu n'a pas joué : le titulaire reste, quelle que soit sa note.
   - Aucun des deux n'a joué : on passe aux remplacements automatiques.
2. **Ensuite les remplacements automatiques**, avec les remplaçants encore disponibles. Un titulaire qui n'a pas joué est remplacé par le **premier remplaçant du même poste** qui a joué (dans l'ordre du banc).
   - Personne au même poste : on prend un remplaçant d'un **poste plus défensif**. Il ne peut que **monter**, avec un malus de **−1 par ligne sautée** [L1][T] :
     - un D remplace un M (−1) ou un A (−2) ;
     - un M remplace un A (−1), mais jamais un D ;
     - un A ne remplace personne d'autre qu'un A ;
     - un G ne remplace qu'un G, et rien ne remplace un G sauf le gardien remplaçant.
3. **Personne ne peut entrer : Rotaldo**, avec une note de **2,5**.
   - **Chaque lot de 3 Rotaldos** dans l'équipe finale = **1 CSC** de Rotaldo (maximum 3 CSC à partir de 9 Rotaldos).
   - Un Rotaldo fait aussi chuter la moyenne de sa ligne, ce qui aide les buts MPG adverses.
- Gardien : le titulaire n'est remplacé par le n°2 que s'il n'a pas joué.

### 4.2 Remplacements live

- On valide un 11 de départ et un gardien remplaçant. On peut ensuite faire entrer **n'importe quel joueur de l'effectif** (hors gardien) pendant tout le week-end.
- Conditions :
  - le match du joueur entrant **n'a pas encore commencé** ;
  - chaque titulaire ne peut être remplacé qu'**une seule fois**, donc **10 remplacements maximum**.
- **Pas de remplacement automatique** : un titulaire qui ne joue pas et qu'on ne remplace pas (ou qu'on remplace par un joueur qui ne joue pas non plus) devient un **Rotaldo**.
- Gardien : comme en tactique, le n°2 n'entre que si le titulaire n'a pas joué.
- Le capitaine peut être sorti, et il perd alors son bonus.
- Aucun retour en arrière possible.

## 5. Les buts

### 5.1 Buts réels et CSC

- Chaque but réel d'un joueur aligné en fin de match compte pour son équipe.
- Chaque CSC d'un joueur aligné donne un but à l'adversaire. Les CSC de Rotaldo s'ajoutent (voir 4.1).

### 5.2 Buts MPG (virtuels)

Joueurs éligibles : les **joueurs de champ** avec une **note finale ≥ 5** qui **n'ont pas marqué de but réel** (pas de cumul).

- Le gardien ne marque jamais de but MPG.
- **Un seul but MPG maximum** par joueur et par match.

On prend les **notes finales** : bonus défense, capitaine et bonus spéciaux compris, en positif comme en négatif. Les remplacements et les Rotaldos sont déjà appliqués.

Parcours selon le poste :

| Poste | Lignes à franchir, dans l'ordre |
|---|---|
| Défenseur | attaque adv. → milieu adv. → défense adv. → gardien adv. |
| Milieu | milieu adv. → défense adv. → gardien adv. |
| Attaquant | défense adv. → gardien adv. |

Algorithme, pour chaque joueur éligible :

```
n = note finale
pour chaque ligne L du parcours (sauf le gardien) :
    si n > moyenne(L)  → passe
    si n == moyenne(L) → égalité : voir ci-dessous
    sinon               → échec, pas de but
    n -= 1   si c'est la 1re ligne franchie, sinon n -= 0.5
gardien : si n > note du gardien adverse → BUT MPG
```

- La moyenne d'une ligne est la note moyenne des joueurs adverses de cette ligne **dans la compo finale**, Rotaldos à 2,5 compris. Une moyenne n'est pas arrondie, une note l'est à 0,5.
- Exemple, défenseur noté 8 :
  - il bat l'attaque adverse (< 8) et passe à 7 ;
  - il bat le milieu (< 7) et passe à 6,5 ;
  - il bat la défense (< 6,5) et passe à 6 ;
  - il marque si le gardien a moins de 6.
- **Égalités** :
  - Ligue classique : **l'équipe à domicile gagne** le duel, qu'elle attaque ou qu'elle défende.
  - **Ligue Express** et **Tournoi** : **avantage à l'attaque** (prime au but).
  - **Play-offs** : terrain neutre, donc avantage à l'attaque (voir §8).
- Une ligne adverse n'est **jamais vide**. Les formations imposent au moins 3 D, 3 M et 1 A, et un poste non pourvu est comblé par un Rotaldo à 2,5, qui compte dans la moyenne [T].

### 5.3 Arrêt MPG

- Un gardien avec une note finale **≥ 8**, bonus compris, annule **un seul but réel** adverse par match [L1][T].
- Il n'annule **ni un but MPG, ni un CSC** [T]. Avec 8 ou plus, il bloque de toute façon presque tous les duels de buts MPG.
- Seuil **≥ 8** confirmé le 21/12/2026 par [L1] (ligue1.com/fr/articles/l1_article_443-) : « Dès qu'un gardien obtient la note de 8 sur 10 ou plus, il annule automatiquement un but réel de ton adversaire. » [L1] ne dit pas si les bonus comptent ; on garde « bonus compris » ([T], et Suarez n'a de sens que s'ils comptent).
- Anomalie connue, non expliquée : le 18/12/2026, dans 90 vrais matchs d'une ligue de Thomas (`tests::matchs_reels`), un gardien noté **8** pile, sans bonus, face à 3 buts réels, n'en a annulé aucun (score réel 3, 2 attendu). Piste la plus probable : sa note est passée de 7,5 à 8 après le calcul du score, puisque [L1] précise que les notes « peuvent évoluer jusqu'à 7 heures après la fin du match ». Un seul cas : on garde la règle officielle.

## 6. Capitaine

- Un capitaine par match, **hors gardien** : **+0,5** sur sa note.
- S'il ne joue pas, le bonus est perdu. Il ne passe pas à son remplaçant.
- On peut en changer à chaque journée.
- Cumulable avec les autres bonus **sauf McDo+**. Exemple : un défenseur capitaine dans une défense à 5 prend +1,5.

## 7. Bonus (atouts)

- **Un seul bonus par match.**
- Le stock dépend de la taille de la ligue (plus de matchs, plus de bonus) et reste personnalisable. Par défaut [G] : **2 managers, 0 atout** (seuls le capitaine et le bonus défense restent) ; **4 managers, 2** ; **6 managers, 6** ; **8 et plus, la panoplie complète**.
- Les atouts non joués en fin de saison sont perdus [G].
- MPG renomme parfois les atouts selon les sponsors : vérifie le nom dans l'application.
- Les bonus restent utilisables jusqu'à la finale des Play-offs.

| Bonus | Effet |
|---|---|
| **Valise à Nanard** | Annule **un but adverse**, réel ou MPG, **mais pas un CSC ni le but des 3 Rotaldos** [T]. **[à vérifier]** Un texte collé par Thomas le 21/12/2026 [T] dit qu'elle s'applique au score total sans viser de joueur. Les vrais matchs le contredisent : l'API MPG montre qu'on **vise un joueur adverse** (`removeGoal.playerId`), et dans les matchs relevés le 18/12/2026 le joueur visé perd son **but MPG** (4 cas sur 4) mais garde son **but réel** (1 cas sur 1, score retrouvé exactement). Le moteur suit les vrais matchs. L'adversaire reçoit **5 M€** (utilisables en mode Expert), même si tu n'encaisses aucun but : le bonus est consommé quoi qu'il arrive. |
| **Zahia** | **+0,5** à chacun de tes titulaires **au coup d'envoi**. Les remplaçants qui entrent n'en profitent pas [G]. **Gardien compris** [T]. C'est un des rares bonus qui touchent le gardien. |
| **Suarez** | **−1** sur la note du **gardien adverse**, et aussi sur son remplaçant s'il entre [G]. |
| **Cheat code 18-26** | **−0,5** sur chaque joueur de champ adverse, appliqué **après les remplacements**, sur les 10 joueurs de champ présents à la fin, y compris en live. |
| **4-2-4** | Tu joues en 4-2-4, caché à l'adversaire jusqu'au début de la journée. Les défenseurs gardent le bonus défense à 4 (+0,5). Si l'adversaire joue Miroir, c'est **lui** qui récupère ces +0,5 de défense. |
| **Miroir** | Le bonus joué par l'adversaire se retourne contre lui. Si l'adversaire n'en joue pas, le miroir est perdu. Deux miroirs joués l'un contre l'autre s'annulent [G]. |
| **McDo+** | **+1** au titulaire de ton choix, **hors gardien**. Non cumulable avec le capitaine. Perdu si le joueur est remplacé [G]. Anciens noms : Uber Eats, Red Bull… [G] |
| **Tonton Pat'** | Adversaire en tactique : **aucun changement tactique** n'est fait, les remplacements automatiques restent actifs. Adversaire en live : **seuls ses 2 premiers changements** comptent. |

- Le **Chapron rouge** (un joueur de champ de chaque équipe remplacé au hasard par un Rotaldo) a existé mais ne fait plus partie de la liste 2025/26. Uber Eats est l'ancien nom de McDo+ et « 4 Decat' » celui du 4-2-4 [G].
- **Ordre de calcul d'un match** [T], cohérent avec [L1] :
  1. **Miroir** : on renvoie l'atout adverse avant tout calcul.
  2. **Remplacements** sur la **note brute**. Le seuil tactique se compare à la note sans bonus. Ensuite les remplacements automatiques ou live, avec −1 par ligne sautée, puis les Rotaldos. **Tonton Pat'** agit à cette étape.
  3. **Modificateurs**, tous additifs, sur la compo finale :
     - bonus défense (titulaires au coup d'envoi) ;
     - capitaine ;
     - McDo+ ;
     - Zahia ;
     - Suarez ;
     - Cheat code (−0,5 sur les 10 joueurs de champ finaux adverses). Il ne déclenche donc aucun remplacement.
  4. **Arrêt MPG** : gardien noté 8 ou plus après bonus, il annule 1 but réel.
  5. **Buts MPG** sur les notes finales : note ≥ 5, puis franchissement des lignes.
  6. **Valise à Nanard** : −1 but adverse au score final, hors CSC (d'après les vrais matchs : le but MPG du joueur visé, voir le tableau).
  7. Les **CSC de Rotaldo** s'ajoutent au score adverse.

## 8. Formats et options de ligue

- **Play-offs** (option admin au lancement) :
  - 2, 4, 6 ou 8 qualifiés, matchs à élimination directe jusqu'à la finale ;
  - **terrain neutre**, donc **avantage à l'attaque** en cas d'égalité sur un duel [R][G][T]. [L1] disait que le mieux classé « reçoit », mais [T] tranche pour le terrain neutre ;
  - l'admin décide si le mode Expert continue pendant les play-offs.
- **Ligue Express** (depuis 2025/26) :
  - un seul match contre chaque adversaire, **sur terrain neutre** : avantage à l'attaque en cas d'égalité ;
  - par exemple, à 6 managers, 5 journées plus les play-offs.

## 9. Mode Expert (mercato permanent)

- Payant : **2 € par manager de la ligue**. [L1] écrit « par joueur », au sens des participants.
- Fin de saison, pour relancer la ligue [G] : soit chacun garde son équipe (revente possible à la cote), soit chacun garde 3 joueurs (1 D, 1 M, 1 A) rachetés à leur prix d'achat, soit tout le monde repart de zéro. Primes optionnelles de 50, 30 et 20 M€, aux 3 premiers ou aux 3 derniers. N'importe qui peut l'activer, et il vaut pour toute la ligue, le temps de la ligue en cours.
- **Vente** à la **cote du moment**, avec l'argent récupéré tout de suite. Un joueur vendu ne peut être racheté qu'après **48 h**. Les adversaires reçoivent une notification.
- **Achat** parmi les joueurs libres, avec le même système d'enchères :
  - résolution **chaque jour à 3 h CET** ;
  - en cas d'égalité, le premier à avoir validé son enchère gagne ;
  - un transfert fait pendant une journée de championnat n'est effectif qu'après les matchs.
- **Cotes mises à jour tous les mois** (performances, blessures).
- **+50 M€** pour chaque manager à mi-championnat.
- **Black market** : prêts ou transferts entre managers, avec joueurs, argent et bonus. **Un seul deal à la fois**, valable 24 h, annulable.
- **Liste des transferts** :
  - **sans clause** : le joueur est simplement marqué transférable ;
  - **avec clause libératoire** : le joueur est mis sur le marché (« la banque »), et un adversaire peut l'acheter au mercato quotidien sans négocier.

## 10. Mode Tournoi

- Élimination directe sur un match, entre amis ou en tournoi public.
- **Pas de mercato** :
  - **18 joueurs maximum**, **250 M€**, chaque joueur coûte sa **cote** ;
  - **3 joueurs maximum par club** ;
  - deux adversaires peuvent avoir des joueurs en commun.
- **Pas de bonus**, sauf le **capitaine** et le **bonus défense**. Pas de mode Expert.
- On découvre l'adversaire **1 h avant** la journée. Compo en **remplacements tactiques** uniquement.
- Entre deux tours, on peut **changer 1 joueur** si le budget le permet. On peut vendre pour financer.
- Option : **+5 M€ par tour passé**, à partir du 1er tour, avec toujours 18 joueurs maximum.
- Option payante « **Joker transferts** » : jusqu'à **2 joueurs en plus** pour le prochain match, gardés jusqu'au bout. Les crédits ne se reportent pas d'un tour à l'autre. Activable 1 fois par tour.
- Égalité de notes sur un duel de but MPG : **avantage à l'attaque** pour les deux équipes.
- **Égalité de score**, départage dans cet ordre :
  1. meilleure **moyenne des 11 joueurs alignés en fin de match**, capitaine (+0,5) compris mais **sans le bonus défense** ;
  2. meilleure moyenne d'attaque, puis de milieu, puis de défense, puis de gardien ;
  3. tirage au sort.

## 11. Ce que l'app mpg-coach couvre aujourd'hui

| Règle | État dans l'app |
|---|---|
| Effectif minimum (2/6/6/4) et budget de 500 M€ | ✅ enchères (`optimizer.rs`, `rules.tsx`) |
| Tournoi : 250 M€, 18 joueurs maximum, 3 joueurs maximum par club | ✅ valeurs par défaut du sac à dos, modifiables |
| 7 dispositifs, banc de 7 dont 1 G | ✅ compo |
| Bonus défense (+0,5 / +1) | ✅ ajouté au score de chaque dispositif (`defense_bonus`) |
| Buts MPG (franchissement des lignes) | ✅ moteur de match (`sim.rs`) ; le dispositif est choisi en simulant des matchs contre un adversaire type |
| Banc qui couvre G, D, M et A, rangé dans l'ordre du poste | ✅ compo |
| Poste vide compté comme Rotaldo (2,5) | ✅ score de la compo, sans ses CSC |
| Changements tactiques programmés (seuils) | ✅ conseillés : 6 max, même poste, seuil = indice du remplaçant − bonus perdus par le titulaire (défense, capitaine), arrondi au demi-point inférieur, + 1 (réglé par la simulation de matchs) |
| Capitaine (+0,5, hors gardien) | ✅ conseillé : meilleur joueur de champ selon l'indice et la probabilité de jouer |
| Bonus (Valise, Zahia, Suarez, Cheat code, 4-2-4, Miroir, McDo+, Tonton Pat') | 🟡 Zahia, Cheat code, Suarez et McDo+ (cible) simulés (`sim.rs`) et classés en points par match pour l'effectif (`rank_bonuses`), filtrés par le stock saisi ; Valise, 4-2-4, Miroir et Tonton Pat' dépendent de l'adversaire, pas simulés |
| Arrêt MPG du gardien (note ≥ 8) | 🟡 dans le moteur de match, donc dans le choix du dispositif ; seuil à vérifier (§5.3) |
| Mode Expert (vente à la cote, +50 M€) | ❌ |
