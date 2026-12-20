import { useEffect, useState } from 'react';
import { Shirt, TriangleAlert } from 'lucide-react';
import { api, LEAGUE_NAMES, type Draft, type League, type LineupRes, type Player, type Squad } from '@/lib/api';
import { Badge } from '@/components/ui/badge';
import { MpgSync } from '@/components/mpgsync';
import { Card, CardContent } from '@/components/ui/card';
import { fmt } from '@/lib/utils';


/** Tableau de bord : toutes les équipes enregistrées, avec leur meilleure compo. Un clic ouvre le détail (page Compo). */
export function Teams({ squads, ready, syncing, open, reload }: { squads: Squad[]; ready: boolean; syncing: boolean; open: (league: League, id: string) => void; reload: () => void }) {
  // tournoi d'abord : c'est l'échéance la plus proche
  const teams = squads.filter((s) => s.ids.length).sort((a, b) => +!!b.tournament - +!!a.tournament).map((squad) => ({ league: squad.league, squad }));
  const [drafts, setDrafts] = useState<Draft[]>([]);
  useEffect(() => { api.drafts().then((d) => setDrafts(d.filter((x) => x.mpg))).catch(() => {}); }, [squads.length, syncing]);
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

  if ((!ready || syncing) && !location.hash.startsWith('#mpg=')) return <p className="text-sm text-muted-foreground">{syncing ? 'Synchronisation MPG…' : ''}</p>;
  // premier lancement : connexion MPG
  if (!teams.length && !drafts.length)
    return (
      <div className="max-w-xl">
        <p className="mb-4 text-[15px] text-muted-foreground">Connecte ton compte MPG : tes équipes de tournoi et tes mercatos de ligue arrivent ici, puis se mettent à jour à chaque ouverture.</p>
        <MpgSync onDone={reload} />
      </div>
    );

  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {drafts.map((d) => (
        <a key={d.id} href="#encheres" onClick={() => localStorage.setItem(`draft-current-${d.league}`, JSON.stringify(d.id))}>
          <Card className="h-full transition-colors hover:bg-accent/40"><CardContent className="space-y-1">
            <div className="flex gap-1.5"><Badge>{LEAGUE_NAMES[d.league]}</Badge><Badge variant="warning">Mercato</Badge></div>
            <div className="text-lg font-semibold leading-tight">{d.name}</div>
            <div className="text-sm text-muted-foreground">Tour {d.round} · {d.owned.length} joueur{d.owned.length > 1 ? 's' : ''} acheté{d.owned.length > 1 ? 's' : ''}</div>
          </CardContent></Card>
        </a>
      ))}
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
      <div className="sm:col-span-2 xl:col-span-3 max-w-xl"><MpgSync onDone={reload} /></div>
    </div>
  );
}

const Stat = ({ v, l }: { v: string; l: string }) => (
  <div className="rounded-md bg-muted py-1.5"><div className="font-semibold tabular">{v}</div><div className="text-[11px] text-muted-foreground">{l}</div></div>
);
