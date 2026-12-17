# MPG coach

Assistant Mon Petit Gazon pour la Ligue 1, la Premier League et la Liga.

- **Compo** : la meilleure formation et le meilleur onze pour la prochaine journée, avec un banc de 7 (dont 1 gardien).
- **Joueurs** : les meilleurs joueurs selon ton budget et le poste. Filtres par cote max, titularisation, club et disponibilité, tri par valeur, valeur par M€ ou indice du prochain match.
- **Tournoi** : les joueurs coûtent leur cote MPG. L'algo trouve l'effectif qui rapporte le plus sous ton budget (min/max par ligne, joueurs imposés ou exclus, plafond par club).
- **Enchères (draft)** : tours à l'aveugle où la plus haute mise gagne. L'algo estime le prix de marché, propose une liste de mises qui tient dans le budget restant et des plans B, puis apprend des prix réels à chaque tour.
- **Championnat** : la prochaine journée avec ses probabilités, le classement et des actus filtrables (blessures, suspensions, retours, compos).

**Stack** : API en Rust (axum, MongoDB, solveur linéaire `good_lp` + `microlp`, pur Rust) et front React avec shadcn/ui (Radix + Tailwind v4), dans un style inspiré des Human Interface Guidelines d'Apple.

## Lancer sur le VPS

```bash
cp .env.example .env              # FOOTBALL_DATA_TOKEN et ADMIN_KEY
docker compose up -d --build
# données Ligue 1 de départ (relevées le 17/12/2026, après la J14)
docker compose exec api mpg-coach seed L1 seed/l1-2026-12-17.json
curl -X POST -H "x-admin-key: $ADMIN_KEY" http://localhost:8080/api/L1/refresh
```

L'app est ensuite sur `http://<vps>:8080`. Pour le HTTPS, mets ton reverse proxy (Caddy, Traefik…) devant le port 8080. Le premier build Rust prend quelques minutes, les suivants réutilisent le cache des dépendances.

## Développement

```bash
docker run -d --name mpg-mongo -p 27017:27017 mongo:7
cd api && cargo test                                   # 10 tests : optimiseurs, scoring, imports CSV/XLSX
MONGO_URL=mongodb://localhost:27017/mpg cargo run      # API sur :3000
MONGO_URL=mongodb://localhost:27017/mpg cargo run -- seed L1 seed/l1-2026-12-17.json
cd web && npm i && npm run dev                         # front sur :5173, proxy /api -> :3000
```

## Les données

| Quoi | Source | Rafraîchissement |
|---|---|---|
| Cotes, notes, titularisations, buts, blessures MPG | Export du tableau joueurs de [MPG Stats](https://www.mpgstats.fr) (bouton « Télécharger »), importé dans l'onglet **Données** | à la main, après chaque journée |
| Calendrier, classement | [football-data.org](https://www.football-data.org) (jeton gratuit, 10 requêtes/min) | `CRON_FIXTURES` |
| Actus | Recherches Google Actualités en RSS par club, plus tes flux dans `NEWS_FEEDS` | `CRON_NEWS` |

- L'import accepte le xlsx, le csv ou le json. Les colonnes sont reconnues automatiquement, y compris les cellules composées de MPG Stats (`6.32/11(6.88/4){5.95/29}`). Fais un **Aperçu** avant d'écrire en base. Quand une cote change, l'ancienne valeur est gardée (`coteHistory`).
- Quand une actu dont le titre cite un seul joueur contient un mot-clé (blessé, suspendu, incertain…), un signal est posé sur ce joueur pendant 7 jours. Le scoring en tient compte, et un « retour » efface le signal.
- **Premier League et Liga** : les codes clubs MPG doivent être reliés aux équipes de football-data. L'onglet Données liste ce qui manque. Complète `aliases()` dans `api/src/football.rs`, ou appelle `POST /api/PL/teams/{fdId}/code {"mpgCode":"MCI"}`.
- Vérifie les conditions d'utilisation de MPG Stats et de Google Actualités pour ton usage. L'app ne scrape rien toute seule.

## Les algos (`api/src/scoring.rs`, `api/src/optimizer.rs`)

- **Indice du prochain match** = 60 % de la moyenne saison (lissée vers la saison passée quand il y a peu de matchs) + 40 % des dernières notes + un bonus ou malus selon la probabilité de victoire. Ces probabilités viennent d'un modèle logistique sur les points et la différence de buts par match, avec un avantage à domicile.
- **Valeur saison** = (note lissée − 4,5 + buts par match) × taux de titularisation, ×0,6 si le joueur est indisponible.
- **Tournoi** : un sac à dos multi-contraintes en programmation linéaire en nombres entiers. Environ 3 ms pour 330 joueurs.
- **Enchères** :
  - Prix estimé = cote × (1 + α × chaleur^1,5).
  - La chaleur vaut 1 pour le meilleur joueur d'une ligne et tombe à 0 au-delà de « managers × besoin minimum ».
  - α dépend du style : prudent 0,35, équilibré 0,65, agressif 1.
  - Ce prix est mélangé avec le ratio médian prix/cote observé par tranche de cote.
  - Le même sac à dos est ensuite résolu sur les besoins restants. Le surplus est réparti sur les cibles, et 20 % sont gardés en réserve.
- **Compo** : un tri par `indice − (1 − proba de jouer) × 2,2` pour chaque ligne, sur les 7 formations MPG.

Les poids sont dans `DEFAULT_WEIGHTS` (scoring) et dans `Style::alpha` (enchères).

## API

- `GET /api/{league}/players`, `/standings`, `/next-round`, `/news?tag=&club=&player=`, `/players/{id}/history`
- `POST /api/{league}/tournament`, `/auction/plan`, `/auction/sales`, `/lineup`
- Admin (en-tête `x-admin-key`) : `POST /api/{league}/import` (multipart `file`, `?dryRun=true`), `/refresh`, `/teams/{fdId}/code`

`{league}` vaut `L1`, `PL` ou `LIGA`.
