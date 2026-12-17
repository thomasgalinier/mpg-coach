import { useMemo, useState } from 'react';
import { Check, Plus, Search, SlidersHorizontal } from 'lucide-react';
import type { Line, Player } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Row, Section } from '@/components/ui/card';
import { Segmented } from '@/components/ui/segmented';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Sheet } from '@/components/ui/sheet';
import { Slider } from '@/components/ui/slider';
import { Switch } from '@/components/ui/switch';
import { Empty, Form, Pos, Status } from '@/components/player';
import { cn, fmt } from '@/lib/utils';

type SortKey = 'seasonValue' | 'valuePerM' | 'nextIndex' | 'cote' | 'avgNote' | 'tituRate' | 'goals';
const SORTS: [SortKey, string][] = [
  ['seasonValue', 'Valeur'], ['valuePerM', 'Valeur par M€'], ['nextIndex', 'Indice prochain match'],
  ['avgNote', 'Note'], ['cote', 'Cote'], ['tituRate', 'Titularisation'], ['goals', 'Buts'],
];
const LINES = [['all', 'Tous'], ['G', 'G'], ['D', 'D'], ['M', 'M'], ['A', 'A']] as const;
const vpm = (p: Player) => (p.seasonValue / Math.max(1, p.cote)) * 10;

export function Players({ players, squad, toggle }: { players: Player[]; squad: string[]; toggle: (id: string) => void }) {
  const [q, setQ] = useState('');
  const [line, setLine] = useState<'all' | Line>('all');
  const [club, setClub] = useState('all');
  const [maxCote, setMaxCote] = useState(60);
  const [minTitu, setMinTitu] = useState(50);
  const [hideOut, setHideOut] = useState(true);
  const [sort, setSort] = useState<SortKey>('seasonValue');
  const [filters, setFilters] = useState(false);
  const [lim, setLim] = useState(50);
  const clubs = useMemo(() => [...new Set(players.map((p) => p.club))].sort(), [players]);
  const mine = new Set(squad);

  const rows = useMemo(() => {
    const n = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
    const nq = n(q);
    const key = (p: Player) => (sort === 'valuePerM' ? vpm(p) : p[sort]);
    return players
      .filter((p) => (!nq || n(p.name).includes(nq)) && (line === 'all' || p.line === line) && (club === 'all' || p.club === club))
      .filter((p) => p.cote <= maxCote && p.tituRate * 100 >= minTitu && (!hideOut || p.available))
      .sort((a, b) => key(b) - key(a));
  }, [players, q, line, club, maxCote, minTitu, hideOut, sort]);

  const add = (p: Player) => (
    <button aria-label={`${mine.has(p.id) ? 'Retirer' : 'Ajouter'} ${p.name}`} onClick={() => toggle(p.id)}
      className={cn('grid size-9 shrink-0 place-items-center rounded-full transition-colors', mine.has(p.id) ? 'bg-primary text-primary-foreground' : 'bg-input text-link')}>
      {mine.has(p.id) ? <Check className="size-4" strokeWidth={3} /> : <Plus className="size-4" strokeWidth={2.5} />}
    </button>
  );

  return (
    <div>
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-52 flex-1">
          <Search className="absolute left-2.5 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input type="search" placeholder="Rechercher" value={q} onChange={(e) => setQ(e.target.value)} className="pl-8" aria-label="Rechercher un joueur" />
        </div>
        <Button variant="secondary" onClick={() => setFilters(true)}><SlidersHorizontal /> Filtres</Button>
      </div>
      <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
        <Segmented label="Poste" value={line} onChange={setLine} options={LINES} className="w-full sm:w-auto" />
        <Select value={sort} onValueChange={(v) => setSort(v as SortKey)}>
          <SelectTrigger aria-label="Trier par" className="text-link">Trier : <SelectValue /></SelectTrigger>
          <SelectContent>{SORTS.map(([k, t]) => <SelectItem key={k} value={k}>{t}</SelectItem>)}</SelectContent>
        </Select>
      </div>
      <p className="section-footer">
        {rows.length} joueurs · cote ≤ {maxCote} M€ · titu ≥ {minTitu} %{club !== 'all' && ` · ${club}`}. La valeur mesure ce qu'un joueur rapporte par journée.
      </p>

      {/* mobile : liste groupée */}
      <div className="mt-3 md:hidden">
        <Section>
          {rows.slice(0, lim).map((p) => (
            <Row key={p.id} className="items-start">
              <Pos p={p} />
              <div className="min-w-0 flex-1">
                <div className="flex items-baseline justify-between gap-2">
                  <span className="truncate font-medium">{p.name}</span>
                  <span className="shrink-0 text-[15px] tabular">{p.cote} M€</span>
                </div>
                <div className="flex flex-wrap gap-x-2 text-[13px] text-muted-foreground tabular">
                  <span>{p.club}</span><span>note {fmt(p.avgNote)} ({p.nbNotes})</span><span>titu {Math.round(p.tituRate * 100)} %</span><span>{p.goals} buts</span>
                </div>
                <div className="mt-1 flex items-center justify-between gap-2">
                  <Form notes={p.lastNotes} />
                  <span className="text-[13px] text-muted-foreground">val. <b className="text-foreground">{fmt(p.seasonValue)}</b></span>
                </div>
                <Status p={p} />
              </div>
              {add(p)}
            </Row>
          ))}
        </Section>
      </div>

      {/* écran large : tableau */}
      <div className="mt-3 hidden overflow-x-auto rounded-xl bg-card md:block">
        <table className="w-full text-[15px] tabular">
          <thead className="text-left text-[13px] text-muted-foreground">
            <tr className="border-b">
              {['Joueur', 'Club', 'Cote', 'Note', 'Titu', 'Buts', 'Forme', 'Indice', 'Valeur', 'Val./M€', ''].map((h) => <th key={h} className="px-3 py-2.5 font-normal">{h}</th>)}
            </tr>
          </thead>
          <tbody>
            {rows.slice(0, lim).map((p) => (
              <tr key={p.id} className="border-b last:border-0 hover:bg-input/50">
                <td className="px-3 py-2"><div className="flex items-center gap-2"><Pos p={p} /><div><div className="font-medium">{p.name}</div><Status p={p} /></div></div></td>
                <td className="px-3">{p.club}</td>
                <td className="px-3">{p.cote}</td>
                <td className="px-3"><b>{fmt(p.avgNote)}</b> <span className="text-[13px] text-muted-foreground">({p.nbNotes})</span></td>
                <td className="px-3">{Math.round(p.tituRate * 100)} %</td>
                <td className="px-3">{p.goals}</td>
                <td className="px-3"><Form notes={p.lastNotes} /></td>
                <td className="px-3 font-semibold">{fmt(p.nextIndex)}</td>
                <td className="px-3">{fmt(p.seasonValue)}</td>
                <td className="px-3">{fmt(vpm(p))}</td>
                <td className="px-3">{add(p)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {rows.length > lim && <Button variant="plain" className="mx-auto mt-3 flex" onClick={() => setLim(lim + 100)}>Afficher {Math.min(100, rows.length - lim)} de plus</Button>}
      {!rows.length && <div className="mt-3"><Empty>Aucun joueur ne correspond à ces filtres.</Empty></div>}

      <Sheet open={filters} onOpenChange={setFilters} title="Filtres" action={<button className="font-semibold text-link" onClick={() => setFilters(false)}>OK</button>}>
        <Section title="Budget" footer="Cote MPG maximale d'un joueur.">
          <Row className="flex-col items-stretch gap-1"><div className="flex justify-between"><span>Cote max</span><b className="tabular">{maxCote} M€</b></div><Slider min={1} max={60} value={[maxCote]} onValueChange={([v]) => setMaxCote(v)} aria-label="Cote max" /></Row>
        </Section>
        <Section title="Temps de jeu">
          <Row className="flex-col items-stretch gap-1"><div className="flex justify-between"><span>Titularisation min</span><b className="tabular">{minTitu} %</b></div><Slider min={0} max={100} step={10} value={[minTitu]} onValueChange={([v]) => setMinTitu(v)} aria-label="Titularisation minimum" /></Row>
          <Row className="justify-between"><label htmlFor="hide-out">Masquer les indisponibles</label><Switch id="hide-out" checked={hideOut} onCheckedChange={setHideOut} /></Row>
        </Section>
        <Section title="Club">
          <Row className="justify-between">
            <span>Club</span>
            <Select value={club} onValueChange={setClub}>
              <SelectTrigger aria-label="Club"><SelectValue /></SelectTrigger>
              <SelectContent><SelectItem value="all">Tous</SelectItem>{clubs.map((c) => <SelectItem key={c} value={c}>{c}</SelectItem>)}</SelectContent>
            </Select>
          </Row>
        </Section>
      </Sheet>
    </div>
  );
}
