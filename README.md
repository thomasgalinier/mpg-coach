# MPG coach

Assistant Mon Petit Gazon pour les 7 championnats MPG : Ligue 1, Premier League, Liga, Ligue 2, Serie A, Ligue des Champions et Ligue Super.

Cinq onglets (barre du bas sur iPhone, barre latérale sur grand écran), plus une page **Compte** ouverte depuis l'en-tête :

- **Accueil** : connexion MPG au premier lancement, puis synchro automatique à chaque ouverture. Les équipes ne se créent plus à la main : elles viennent de MPG. Une carte par mercato en cours et par équipe (maillot MPG, formation, indisponibles), le tournoi en premier.
- **Compo** : la meilleure formation et le meilleur onze pour la prochaine journée, avec un banc de 7 (dont 1 gardien). Le dispositif est choisi en simulant 1 000 matchs MPG contre un adversaire type (buts MPG, remplacements, Rotaldos compris).
- **Joueurs** : les meilleurs joueurs selon ton budget et le poste. Filtres par cote max, titularisation, club et disponibilité, tri par valeur, valeur par M€ ou indice du prochain match.
- **Mercato**, en deux vues :
  - **Tournoi** : les joueurs coûtent leur cote MPG. L'algo trouve l'effectif qui rapporte le plus sous ton budget (min/max par ligne, joueurs imposés ou exclus, plafond par club).
  - **Enchères (ligue)** : tours à l'aveugle où la plus haute mise gagne. L'algo estime le prix de marché, propose une liste de mises qui tient dans le budget restant et des plans B, puis apprend des prix réels à chaque tour.
- **Ligue** : la prochaine journée avec ses probabilités, le classement et des actus filtrables (blessures, suspensions, retours, compos).
- **Compte** : changement de mot de passe, déconnexion, et les **Données** (import manuel et rafraîchissement, avec la clé admin).

Les logos des clubs viennent de MPG Stats (`ls` de chaque club), les maillots des équipes de la synchro MPG (`jerseyUrl`).

**Stack** : API en Rust (axum, MongoDB, solveur linéaire `good_lp` + `microlp`, pur Rust) et front React avec shadcn/ui (Radix + Tailwind v4), aux couleurs de MPG.

## Lancer sur le VPS

```bash
cp .env.example .env              # ADMIN_KEY, ALLOWED_EMAILS
docker compose up -d --build      # l'API charge les 7 championnats depuis MPG Stats au démarrage
```

**Connexion** : e-mail et mot de passe, sans service externe. La première connexion d'une adresse de `ALLOWED_EMAILS` crée le compte avec le mot de passe saisi (haché en PBKDF2-HMAC-SHA256). 5 essais ratés bloquent le compte 5 minutes. Le mot de passe se change dans la page Compte, ce qui déconnecte les autres appareils. Pas de « mot de passe oublié » : supprimer le compte dans la collection `users` de Mongo, ses équipes restent. Chaque compte a ses équipes et son stock d'atouts. Le premier compte créé récupère les équipes enregistrées avant la connexion.

**Synchro MPG** (onglet Équipes) : MPG n'accepte plus la connexion par mot de passe (`/user/sign-in` répond `legacySignInDisabled`, le site passe par Auth0). Un favori « Envoyer à MPG coach », lancé sur mpg.football, lit le jeton du site dans le `localStorage` et revient sur l'app, qui importe les équipes. On peut aussi coller le jeton. Il est gardé sur le compte jusqu'à son expiration (30 jours), effaçable : depuis le téléphone, « Synchroniser » suffit. Tournois et ligues sont importés ; une ligue n'a d'équipe qu'une fois son mercato commencé.

L'app est ensuite sur `http://<vps>:8080`. Pour le HTTPS, mets ton reverse proxy (Caddy, Traefik…) devant le port 8080. Le premier build Rust prend quelques minutes, les suivants réutilisent le cache des dépendances.

## Développement

```bash
docker run -d --name mpg-mongo -p 27017:27017 mongo:7
cd api && cargo test                                   # optimiseurs, scoring, imports, lecture MPG Stats
MONGO_URL=mongodb://localhost:27017/mpg cargo run      # API sur :3000, données MPG Stats chargées au démarrage
cd web && npm i && npm run dev                         # front sur :5173, proxy /api -> :3000
```

## Les données

| Quoi | Source | Rafraîchissement |
|---|---|---|
| Joueurs, cotes, notes, titularisations, buts, blessures et suspensions, prix moyens aux enchères MPG, clubs, classement, calendrier et probabilités des bookmakers | JSON public de [MPG Stats](https://www.mpgstats.fr) : `https://backend.mpgstats.fr/leagues/{Ligue-1,Premier-League,Liga,Ligue-2,Serie-A,Ligue-des-Champions,Ligue-Super}.json`, une requête par championnat (`api/src/mpgstats.rs`) | au démarrage et `CRON_MPG` (toutes les 2 h) |
| Actus | Recherches Google Actualités en RSS par club, plus tes flux dans `NEWS_FEEDS` | `CRON_NEWS` |

- Quand une cote change, l'ancienne valeur est gardée (`coteHistory`). Un joueur qui quitte le championnat est retiré de la base.
- Une blessure, une suspension ou un « hors groupe » prévus par MPG Stats pour le prochain match rendent le joueur indisponible ; « en reprise » ou « dans le groupe » le rendent incertain.
- L'import manuel (Compte › **Données**) reste possible : xlsx, csv ou json, colonnes reconnues automatiquement, y compris les cellules composées de MPG Stats (`6.32/11(6.88/4){5.95/29}`).
- L'API officielle MPG (`api.mpg.football/api/data/championship-players-pool/{1..7}`) donne aussi les joueurs sans connexion ; elle n'est pas utilisée car MPG Stats contient en plus les blessures, le calendrier et les prix d'enchères.
- Quand une actu dont le titre cite un seul joueur contient un mot-clé (blessé, suspendu, incertain…), un signal est posé sur ce joueur pendant 7 jours. Le scoring en tient compte, et un « retour » efface le signal.
- MPG Stats et Google Actualités n'ont pas d'API publique documentée : vérifie leurs conditions d'utilisation pour ton usage. L'app se limite à deux appels par jour et par championnat pour MPG Stats.

## Les algos (`api/src/scoring.rs`, `api/src/optimizer.rs`)

- **Indice du prochain match** = 60 % de la moyenne saison (lissée vers la saison passée quand il y a peu de matchs) + 40 % des dernières notes + un bonus ou malus selon la probabilité de victoire. Ces probabilités sont celles des bookmakers fournies par MPG Stats ; à défaut (Ligue des Champions), un modèle logistique sur les points et la différence de buts par match, avec un avantage à domicile.
- **Valeur saison** = (note lissée − 4,5 + buts par match) × taux de titularisation, ×0,6 si le joueur est indisponible.
- **Tournoi** : un sac à dos multi-contraintes en programmation linéaire en nombres entiers. Environ 3 ms pour 330 joueurs.
- **Enchères** :
  - Mise par chance de gagner : MPG Stats donne, pour chaque joueur et chaque taille de ligue (6, 8, 10), les prix payés sur 6 semaines et son taux d'achat au tour 1. Chance de gagner = 1 − taux d'achat × part des prix au-dessus de la mise. L'app mise le minimum pour gagner avec 50 % (prudent), 60 % (équilibré) ou 70 % (agressif) de chances, et l'affiche à côté de chaque mise.
  - Sans prix MPG Stats : cote × ratio prix/cote de la ligne observé sur MPG (plus pour les cotes ≥ 30 et ≥ 40), le prix moyen MPG comptant pour 70 % du ratio, × une marge selon le nombre de managers (0,91 à 2, 0,98 à 6, 1,05 à 10 ; prudent − 0,1, agressif + 0,1).
  - Ce prix est mélangé avec le ratio médian prix/cote observé dans la ligue (ventes synchronisées), par tranche de cote.
  - À partir du 2e tour, les autres managers comptent : un manager actif mise à peu près son budget restant par place à remplir ; celui qui a tout payé à la cote est ignoré ; on ne mise jamais plus que ce que le plus riche peut payer.
  - Le même sac à dos est ensuite résolu sur les besoins restants. Le surplus est réparti sur les cibles, et 20 % sont gardés en réserve.
- **Compo** : un tri par `indice − (1 − proba de jouer) × 2,2` pour chaque ligne, sur les 7 formations MPG.

Les poids sont dans `DEFAULT_WEIGHTS` (scoring) et dans `Style::target` et `Style::margin` (enchères).

## API

- `GET /api/{league}/players`, `/standings`, `/next-round`, `/news?tag=&club=&player=`, `/players/{id}/history`
- `POST /api/{league}/tournament`, `/auction/plan`, `/auction/sales`, `/lineup`
- `GET /api/leagues`
- Connexion : `POST /api/auth/login` `{email, password}` (crée le compte à la première connexion, pose le cookie de session), `GET /api/auth/me`, `POST /api/auth/logout`, `POST /api/auth/password` `{current, new}`
- Compte connecté : `POST /api/mpg/sync` `{token}` (importe les équipes MPG), `GET /api/squads`, `PUT|DELETE /api/squads/{id}` (équipe et stock d'atouts)
- Admin (en-tête `x-admin-key`) : `POST /api/{league}/import` (multipart `file`, `?dryRun=true`), `/refresh`

`{league}` vaut `L1`, `PL`, `LIGA`, `L2`, `SA`, `LDC` ou `LS`.
