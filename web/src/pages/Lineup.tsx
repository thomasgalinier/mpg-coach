import { useEffect, useState } from 'react';
import { Copy, X } from 'lucide-react';
import { toast } from 'sonner';
import { api, type League, type LineupRes, type Player } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Row, Section } from '@/components/ui/card';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Empty, PlayerPicker, PlayerRow } from '@/components/player';
import { cn, fmt } from '@/lib/utils';

const FORMATIONS = ['3-4-3', '3-5-2', '4-3-3', '4-4-2', '4-5-1', '5-3-2', '5-4-1'];
const ORDER = 'GDMA';

export function Lineup({ league, players, squad, setSquad, fixtures }: {
  league: League; players: Player[]; squad: string[]; setSquad: (ids: string[]) => void; fixtures: Map<string, string>;
}) {
  const [formation, setFormation] = useState('auto');
  const [res, setRes] = useState<LineupRes | null>(null);
  const byId = new Map(players.map((p) => [p.id, p]));
  const mine = squad.map((id) => byId.get(id)).filter((p): p is Player => !!p).sort((a, b) => ORDER.indexOf(a.line) - ORDER.indexOf(b.line) || b.nextIndex - a.nextIndex);

  useEffect(() => {
    if (!squad.length) return setRes(null);
    api.lineup(league, { squad, formation: formation === 'auto' ? undefined : formation }).then(setRes).catch((e) => toast.error(e.message));
  }, [league, squad.join(','), formation]); // eslint-disable-line react-hooks/exhaustive-deps

  const copy = async () => {
    if (!res) return;
    const cap = res.bench.concat(Object.values(res.xi).flat()).find((p) => p.id === res.captain);
    const t = `${res.formation}\n` + (['G', 'D', 'M', 'A'] as const).map((l) => `${l} : ${res.xi[l].map((p) => p.name).join(', ')}`).join('\n') + `\nBanc : ${res.bench.map((p) => p.name).join(', ')}` + (cap ? `\nCapitaine : ${cap.name}` : '');
    try {
      await navigator.clipboard.writeText(t);
      toast.success('Compo copiée');
    } catch {
      toast.error('Copie refusée par le navigateur');
    }
  };

  const rows: ['A' | 'M' | 'D' | 'G', number][] = [['A', 15], ['M', 40], ['D', 65], ['G', 87]];

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
      <div>
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-[15px] text-muted-foreground">
            {res ? <>Indice moyen <b className="text-foreground tabular">{fmt(Object.values(res.xi).flat().reduce((s, p) => s + p.nextIndex, 0) / 11)}</b></> : 'Ajoutez votre effectif'}
          </p>
          <Select value={formation} onValueChange={setFormation}>
            <SelectTrigger aria-label="Formation" className="text-link"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="auto">Meilleure formation</SelectItem>
              {FORMATIONS.map((f) => <SelectItem key={f} value={f}>{f}</SelectItem>)}
            </SelectContent>
          </Select>
        </div>
        <div className="relative mx-auto aspect-[68/92] max-h-[76vh] overflow-hidden rounded-[22px] bg-[repeating-linear-gradient(180deg,var(--pitch)_0_9%,var(--pitch-2)_9%_18%)] shadow-[0_20px_50px_-20px_rgba(0,0,0,0.45)]">
          <svg className="absolute inset-0 size-full" viewBox="0 0 68 92" preserveAspectRatio="none" aria-hidden="true" fill="none" stroke="rgba(255,255,255,.45)" strokeWidth=".35">
            <rect x="2" y="2" width="64" height="88" rx="1" /><line x1="2" y1="46" x2="66" y2="46" /><circle cx="34" cy="46" r="7.5" />
            <rect x="15" y="74" width="38" height="16" /><rect x="25" y="84" width="18" height="6" /><rect x="15" y="2" width="38" height="16" /><rect x="25" y="2" width="18" height="6" />
          </svg>
          {res && rows.map(([l, y]) => (
            <div key={l} className="absolute inset-x-0 flex -translate-y-1/2 justify-evenly" style={{ top: `${y}%` }}>
              {res.xi[l].map((p) => (
                <div key={p.id} className="flex w-[22%] max-w-28 flex-col items-center gap-1 text-center text-white">
                  <span className={cn('relative grid size-11 place-items-center rounded-full text-[15px] font-bold tabular shadow-lg ring-2', p.available ? 'ring-white/80' : 'ring-destructive ring-4', l === 'G' ? 'bg-[#5ac8fa] text-[#06344a]' : 'bg-white text-black')}>
                    {fmt(p.nextIndex, 1)}
                    {res.captain === p.id && <span aria-label="Capitaine" className="absolute -right-1.5 -top-1.5 grid size-5 place-items-center rounded-full bg-amber-400 text-[11px] font-bold text-black">C</span>}
                  </span>
                  <span className="max-w-full truncate rounded-full bg-black/45 px-2 py-0.5 text-[12px] font-semibold backdrop-blur">{p.name.split(' ').slice(1).join(' ') || p.name}</span>
                  <span className={cn('text-[11px]', p.available ? 'text-white/80' : 'rounded bg-destructive px-1 font-medium text-white')}>{p.available ? `${fixtures.get(p.club) ?? p.club} · ${Math.round(p.playProb * 100)} %` : (p.injury ?? p.newsFlag ?? 'indisponible')}</span>
                </div>
              ))}
            </div>
          ))}
          {!res && <p className="absolute inset-x-8 top-[42%] rounded-2xl bg-black/40 p-4 text-center text-[15px] text-white backdrop-blur">Ajoutez des joueurs, ou générez un effectif depuis Tournoi ou Enchères.</p>}
        </div>
        {res && res.missing > 0 && <p className="section-footer text-destructive">Il manque {res.missing} joueur(s) disponible(s) pour cette formation.</p>}
      </div>

      <div>
        {res && (
          <Section title="Banc" footer="7 remplaçants dont 1 gardien et au moins un D, un M et un A, dans l'ordre à saisir sur MPG (un D est le seul à pouvoir remplacer un D).">
            {res.bench.map((p) => <PlayerRow key={p.id} p={p} right={<span className="text-[15px] tabular">{fmt(p.nextIndex, 1)}</span>} />)}
          </Section>
        )}
        {res && <Button variant="tinted" className="mt-3 w-full" onClick={copy}><Copy /> Copier la compo</Button>}
        <Section title={`Mon effectif · ${mine.length}`}>
          <PlayerPicker players={players} label="Ajouter un joueur" exclude={squad} onPick={(id) => setSquad([...squad, id])} />
          {mine.map((p) => (
            <PlayerRow key={p.id} p={p} right={
              <button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center text-muted-foreground" onClick={() => setSquad(squad.filter((x) => x !== p.id))}><X className="size-5" /></button>
            } />
          ))}
          {!mine.length && <Row className="text-muted-foreground">Effectif vide</Row>}
        </Section>
        {!players.length && <Empty>Aucun joueur chargé : importez des données dans l'onglet Données.</Empty>}
      </div>
    </div>
  );
}
