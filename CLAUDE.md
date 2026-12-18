# mpg-coach

Assistant Mon Petit Gazon (fantasy foot) pour les 7 championnats MPG : compo, joueurs, tournoi, enchères, championnat. Voir `README.md` pour les fonctionnalités et la stack.

## Règles du jeu

**Toutes les règles MPG sont dans `REGLES.md`. Lis-le avant de toucher au scoring, à la compo, au tournoi ou aux enchères.**
- Ne code jamais une règle de mémoire. Si elle n'est pas dans `REGLES.md` ou qu'elle y est marquée **[à vérifier]**, demande à Thomas ou cherche la source, puis mets à jour `REGLES.md` **avant** le code.
- Une règle implémentée dans l'app se coche dans le tableau de la section 11 de `REGLES.md`.
- Les règles changent chaque saison (été). En cas de doute, la référence est https://mpg.football/rules/league/home.

## Code

- `api/` : Rust (axum, MongoDB, `good_lp` + `microlp`).
  - `scoring.rs` : indice du prochain match, valeur saison. Les poids sont dans `DEFAULT_WEIGHTS`.
  - `optimizer.rs` : compo, sac à dos du tournoi, plan d'enchères.
  - `mpgstats.rs` : import des JSON MPG Stats.
  - `ingest.rs` : import manuel.
  - `news.rs` : actus en RSS.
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
```

## Conventions

- Textes de l'UI, README et messages de commit en **français**.
- UI mobile d'abord : champs en 16 px minimum, sinon iOS zoome.
- Pas de nouvelle dépendance si quelques lignes suffisent.
- Prod : `docker compose up -d --build` sur le VPS. Le même VPS fait tourner d'autres projets en prod : ne touche qu'aux conteneurs `mpg-coach-*`.
