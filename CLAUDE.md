# mpg-coach

Assistant Mon Petit Gazon (fantasy foot) pour les 7 championnats MPG : compo, joueurs, tournoi, enchères, championnat. Voir `README.md` pour les fonctionnalités et la stack.

## Règles du jeu

**Toutes les règles MPG sont dans `REGLES.md`. Lis-le avant de toucher au scoring, à la compo, au tournoi ou aux enchères.**
- Ne code jamais une règle de mémoire. Si elle n'est pas dans `REGLES.md` ou qu'elle y est marquée **[à vérifier]**, demande à Thomas ou cherche la source, puis mets à jour `REGLES.md` **avant** le code.
- Une règle implémentée dans l'app se coche dans le tableau de la section 11 de `REGLES.md`.
- Les règles changent chaque saison (été). En cas de doute, la référence est https://mpg.football/rules/league/home.

## Chantiers

Les prochains chantiers, dont la simulation de matchs entiers, sont dans `TODO.md`. Lis-le avant de toucher au scoring ou à la compo.

## Code

- `api/` : Rust (axum, MongoDB, `good_lp` + `microlp`).
  - `scoring.rs` : indice du prochain match, valeur saison. Les poids sont dans `DEFAULT_WEIGHTS`.
  - `optimizer.rs` : compo, sac à dos du tournoi, plan d'enchères.
  - `mpgstats.rs` : import des JSON MPG Stats.
  - `ingest.rs` : import manuel.
  - `news.rs` : actus en RSS.
  - `auth.rs` : comptes e-mail + mot de passe (PBKDF2 maison sur `sha2`), sessions par cookie. Les équipes (`squads`) appartiennent à un compte.
  - `mpg.rs` : synchro des équipes du compte MPG (api.mpg.football, jeton Auth0 venu du navigateur, gardé sur le compte jusqu'à son expiration (30 j) pour synchroniser depuis le téléphone, effaçable). Joueurs reliés par `mpgId` (champ `k` de MPG Stats).
  - `sim.rs` : moteur de match MPG (remplacements, Rotaldos, buts MPG, arrêt du gardien). Sert à choisir le dispositif de la compo (`best_formation_sim`) et à la simulation.
  - `routes.rs` : API HTTP.
  - `tests.rs` : tests.
- `web/` : React 18 + Vite + shadcn/ui (Radix, Tailwind v4), une page par onglet dans `src/pages/`, client API dans `src/lib/api.ts`.
- Codes de championnat : `L1`, `PL`, `LIGA`, `L2`, `SA`, `LDC`, `LS`. Postes : `G`, `D`, `M`, `A`.

## Commandes

```bash
docker run -d --name mpg-mongo -p 27017:27017 mongo:7
cd api && cargo test
MONGO_URL=mongodb://localhost:27017/mpg cargo run   # :3000
cd web && npm i && npm run dev                      # :5173, proxy /api -> :3000
cd web && npm run build                             # tsc + vite, à passer avant un commit front
# backtest de l'indice et de la probabilité de jouer, sur les JSON bruts de backend.mpgstats.fr/leagues/{Ligue-1,Premier-League,Liga,Serie-A}.json
BACKTEST_DIR=/dossier/des/json cargo test --release backtest -- --ignored --nocapture
# simulation de matchs MPG entiers (sim.rs) sur les mêmes JSON : compare des variantes de compo à l'app actuelle
BACKTEST_DIR=/dossier/des/json cargo test --release simulation -- --ignored --nocapture
# moteur de match contre de vrais matchs de ligue MPG (JSON de GET /division/{id}/game-week/{n}/matches)
MPG_MATCHES_DIR=/dossier cargo test matchs_reels -- --ignored --nocapture
# saisons 2024 et 2025 de l'API MPG (fiches joueur téléchargées avec le jeton) au format MPG Stats, pour les mêmes tests
python3 api/scripts/mpg_hist.py /dossier/des/fiches /dossier/de/sortie   # puis BACKTEST_DIR=/dossier/de/sortie/2024
# rapport sur les vrais mercatos (mercato_log de prod, par ssh) : estimation des prix, marge, prix par tour
python3 api/scripts/mercato_report.py
```

- Les poids de `DEFAULT_WEIGHTS` viennent du backtest, les seuils des changements tactiques de la simulation. Relance-les avant d'y toucher.
- Enchères : champ `a` du JSON MPG Stats (6 semaines de ventes MPG) lu en lois de prix par taille de ligue (`PriceLaw`, suffixes 6/8/10 : `Q26`, `BR16`…). `sa` (3 semaines), `lm` (100 dernières ventes) et `player/auctions/{id}.json` (par tour, saisons passées) existent mais ne sont pas utilisés.
- Dans le JSON MPG Stats, `Oa`/`On` cumulent la saison passée **et** la saison en cours. La saison passée se recalcule à partir des matchs (`prev_season`).

## Conventions

- Textes de l'UI, README et messages de commit en **français**.
- UI mobile d'abord : champs en 16 px minimum, sinon iOS zoome.
- Pas de nouvelle dépendance si quelques lignes suffisent.
- Prod : `docker compose up -d --build` sur le VPS. Le même VPS fait tourner d'autres projets en prod : ne touche qu'aux conteneurs `mpg-coach-*`.
