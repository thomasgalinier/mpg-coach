import { useEffect, useState } from 'react';
import { Shirt, TriangleAlert } from 'lucide-react';
import { api, LEAGUE_NAMES, type League, type LineupRes, type Player, type Squad } from '@/lib/api';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { fmt } from '@/lib/utils';


/** Tableau de bord : toutes les équipes enregistrées, avec leur meilleure compo. Un clic ouvre le détail (page Compo). */
export function Teams({ squads, ready, open }: { squads: Squad[]; ready: boolean; open: (league: League, id: string) => void }) {
  const teams = squads.filter((s) => s.ids.length).map((squad) => ({ league: squad.league, squad }));
  const [res, setRes] = useState<Record<string, LineupRes>>({});
  const [names, setNames] = useState<Record<string, Player>>({});
  useEffect(() => {
    [...new Set(teams.map((t) => t.league))].forEach((l) =>
      api.players(l).then((ps) => setNames((m) => ({ ...m, ...Object.fromEntries(ps.map((p) => [p.id, p])) }))).catch(() => {}),
    );
    teams.forEach(({ league, squad }) =>
      api.lineup(league, { squad: squad.ids, tournament: !!squad.tournament }).then((r) => setRes((m) => ({ ...m, [`${league}:${squad.id}`]: r }))).catch(() => {}),
    );
  }, [squads.map((s) => `${s.id}:${s.tournament}:${s.ids.join()}`).join("|")]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!ready) return null;
  if (!teams.length)
    return (
      <div className="rounded-lg border border-dashed p-8 text-center">
        <p className="font-medium">Aucune équipe pour l'instant</p>
        <p className="mx-auto mt-1 max-w-sm text-sm text-muted-foreground">Importe tes équipes avec la synchro MPG ci-dessus, génère un effectif dans Mercato › Tournoi, ou choisis tes joueurs un par un.</p>
        <div className="mt-4 flex flex-col justify-center gap-2 sm:flex-row">
          <Button asChild><a href="#tournoi">Générer avec le Tournoi</a></Button>
          <Button asChild variant="secondary"><a href="#joueurs">Choisir mes joueurs</a></Button>
        </div>
      </div>
    );

  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {teams.map(({ league, squad }) => {
        const r = res[`${league}:${squad.id}`];
        const all = r ? [...Object.values(r.xi).flat(), ...r.bench] : [];
        const out = squad.ids.map((id) => names[id]).filter((p): p is Player => !!p && !p.available);
        return (
          <button key={`${league}:${squad.id}`} onClick={() => open(league, squad.id)} className="text-left">
            <Card className="h-full transition-colors hover:bg-accent/40">
              <CardContent className="space-y-3">
                <div className="flex items-center gap-3">
                  {squad.jersey
                    ? <img src={squad.jersey} alt="" loading="lazy" className="size-12 shrink-0 object-contain" />
                    : <span className="grid size-12 shrink-0 place-items-center rounded-full bg-muted text-muted-foreground"><Shirt className="size-6" /></span>}
                  <div className="min-w-0 flex-1">
                    <div className="text-lg font-semibold leading-tight">{squad.name}</div>
                    <div className="mt-1 flex gap-1.5"><Badge>{LEAGUE_NAMES[league]}</Badge>{squad.tournament && <Badge variant="warning">Tournoi</Badge>}</div>
                  </div>
                </div>
                {r ? (
                  <>
                    <div className="grid grid-cols-3 gap-2 text-center">
                      <Stat v={r.formation} l="formation" />
                      <Stat v={fmt(Object.values(r.xi).flat().reduce((s, p) => s + p.nextIndex, 0) / 11)} l="indice moy." />
                      <Stat v={`${fmt(all.reduce((s, p) => s + p.cote, 0), 0)} M€`} l="valeur" />
                    </div>
                    <div className="space-y-0.5 text-[13px] text-muted-foreground">
                      {(['G', 'D', 'M', 'A'] as const).map((l) => <div key={l}><b className="text-foreground">{l}</b> {r.xi[l].map((p) => p.name).join(', ') || '–'}</div>)}
                    </div>
                    {out.length > 0 && (
                      <p className="flex items-start gap-1.5 text-[13px] font-medium text-destructive"><TriangleAlert className="mt-0.5 size-4 shrink-0" />{out.map((p) => p.name).join(', ')} : indisponible{out.length > 1 ? 's' : ''} (hors du onze)</p>
                    )}
                    {r.missing > 0 && <p className="text-[13px] text-destructive">Il manque {r.missing} joueur{r.missing > 1 ? 's' : ''} pour un onze complet</p>}
                  </>
                ) : <p className="text-sm text-muted-foreground">{squad.ids.length} joueurs · calcul de la compo…</p>}
              </CardContent>
            </Card>
          </button>
        );
      })}
    </div>
  );
}

const Stat = ({ v, l }: { v: string; l: string }) => (
  <div className="rounded-md bg-muted py-1.5"><div className="font-semibold tabular">{v}</div><div className="text-[11px] text-muted-foreground">{l}</div></div>
);
