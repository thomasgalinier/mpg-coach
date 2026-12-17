import { useEffect, useState } from 'react';
import { api, type League, type LineupRes, type Squad } from '@/lib/api';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import { fmt } from '@/lib/utils';

const NAMES: Record<League, string> = { L1: 'Ligue 1', PL: 'Premier League', LIGA: 'Liga' };

/** Tableau de bord : toutes les équipes enregistrées, avec leur meilleure compo. Un clic ouvre le détail (page Compo). */
export function Teams({ squads, open }: { squads: Squad[]; open: (league: League, id: string) => void }) {
  const teams = squads.filter((s) => s.ids.length).map((squad) => ({ league: squad.league, squad }));
  const [res, setRes] = useState<Record<string, LineupRes>>({});
  useEffect(() => {
    teams.forEach(({ league, squad }) =>
      api.lineup(league, { squad: squad.ids }).then((r) => setRes((m) => ({ ...m, [`${league}:${squad.id}`]: r }))).catch(() => {}),
    );
  }, [squads.map((s) => `${s.id}:${s.ids.join()}`).join('|')]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!teams.length) return <p className="text-muted-foreground">Aucune équipe pour l'instant. Crée un effectif depuis l'onglet Tournoi ou Joueurs, puis donne-lui un nom.</p>;

  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {teams.map(({ league, squad }) => {
        const r = res[`${league}:${squad.id}`];
        const all = r ? [...Object.values(r.xi).flat(), ...r.bench] : [];
        return (
          <button key={`${league}:${squad.id}`} onClick={() => open(league, squad.id)} className="text-left">
            <Card className="h-full transition-colors hover:bg-accent/40">
              <CardContent className="space-y-3">
                <div className="flex items-start justify-between gap-2">
                  <div className="text-lg font-semibold leading-tight">{squad.name}</div>
                  <Badge>{NAMES[league]}</Badge>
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
