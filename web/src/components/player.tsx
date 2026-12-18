import { useMemo, useState } from 'react';
import { Minus, Plus, Search } from 'lucide-react';
import type { Player } from '@/lib/api';
import { Badge } from '@/components/ui/badge';
import { Input } from '@/components/ui/input';
import { Sheet } from '@/components/ui/sheet';
import { Row } from '@/components/ui/card';
import { cn, fmt } from '@/lib/utils';

export const Pos = ({ p }: { p: Pick<Player, 'line' | 'position'> }) => (
  <Badge variant={p.line} className="min-w-8">{p.position}</Badge>
);

const noteTone = (v: number) =>
  v >= 6.5 ? 'bg-green-600 text-white' : v >= 6 ? 'bg-green-500/20 text-green-700 dark:text-green-300' : v >= 5 ? 'bg-input' : v >= 4.5 ? 'bg-orange-500/20 text-orange-700 dark:text-orange-300' : 'bg-red-500/20 text-red-700 dark:text-red-300';

/** Dernières notes : contour pointillé = entré en jeu, ★ = but. */
export function Form({ notes }: { notes: string[] }) {
  return (
    <span className="inline-flex gap-1">
      {notes.map((n, i) => {
        const v = parseFloat(n.replace(/[()]/g, ''));
        const goals = (n.match(/\*/g) ?? []).length;
        const sub = n.startsWith('(');
        return (
          <span key={i} title={n} className={cn('min-w-8 rounded-md px-1 text-center text-[12px] font-semibold leading-5 tabular', sub ? 'border border-dashed border-muted-foreground/60' : noteTone(v))}>
            {isNaN(v) ? '–' : String(v).replace('.', ',')}
            {goals > 0 && <span className="ml-px">{'★'.repeat(Math.min(goals, 3))}</span>}
          </span>
        );
      })}
    </span>
  );
}

export function Status({ p }: { p: Player }) {
  const txt =
    p.newsFlag === 'injured' ? 'Blessé (actu)' : p.newsFlag === 'suspended' ? 'Suspendu (actu)' : p.newsFlag === 'doubtful' ? 'Incertain (actu)' : p.injury;
  if (!txt) return null;
  return <span className={cn('text-[13px]', p.available ? 'text-warning' : 'text-destructive')}>{txt}</span>;
}

/** Logo d'un club réel (MPG Stats), décoratif : le nom du club est toujours écrit à côté. */
export const ClubLogo = ({ src, className }: { src?: string; className?: string }) =>
  src ? <img src={src} alt="" loading="lazy" className={cn('size-4 shrink-0 object-contain', className)} /> : null;

/** Ligne joueur standard d'une liste groupée. */
export function PlayerRow({ p, right, sub }: { p: Player; right?: React.ReactNode; sub?: React.ReactNode }) {
  return (
    <Row>
      <Pos p={p} />
      <div className="min-w-0 flex-1">
        <div className="truncate font-medium">{p.name}</div>
        <div className="flex flex-wrap gap-x-2 text-[13px] text-muted-foreground">
          <span className="inline-flex items-center gap-1"><ClubLogo src={p.clubLogo} />{p.club}</span>
          <span>note {fmt(p.avgNote)}</span>
          <span>titu {Math.round(p.tituRate * 100)} %</span>
          {sub}
          <Status p={p} />
        </div>
      </div>
      {right}
    </Row>
  );
}

/** Champ numérique avec stepper − / + . */
export function Stepper({ value, onChange, min = 0, max = 9999, step = 1, label }: { value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number; label: string }) {
  const set = (v: number) => onChange(Math.min(max, Math.max(min, v)));
  return (
    <div className="flex items-center gap-1">
      <span className="min-w-6 text-right font-semibold tabular" aria-live="polite">{value}</span>
      <div className="inline-flex overflow-hidden rounded-md bg-input">
        <button aria-label={`Moins ${label}`} className="grid h-9 w-10 place-items-center active:bg-black/10" onClick={() => set(value - step)}><Minus className="size-4" /></button>
        <span className="my-2 w-px bg-border" />
        <button aria-label={`Plus ${label}`} className="grid h-9 w-10 place-items-center active:bg-black/10" onClick={() => set(value + step)}><Plus className="size-4" /></button>
      </div>
    </div>
  );
}

/** Recherche de joueur dans une feuille modale. */
export function PlayerPicker({ players, onPick, label, exclude = [] }: { players: Player[]; onPick: (id: string) => void; label: string; exclude?: string[] }) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState('');
  const list = useMemo(() => {
    const n = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
    const nq = n(q);
    const ex = new Set(exclude);
    return players.filter((p) => !ex.has(p.id) && (!nq || n(p.name).includes(nq) || n(p.club).includes(nq))).sort((a, b) => b.seasonValue - a.seasonValue).slice(0, 40);
  }, [players, q, exclude]);
  return (
    <>
      <Row className="cursor-pointer text-link" onClick={() => setOpen(true)} role="button" tabIndex={0} onKeyDown={(e) => e.key === 'Enter' && setOpen(true)}>
        <Plus className="size-5" />
        {label}
      </Row>
      <Sheet open={open} onOpenChange={setOpen} title={label}>
        <div className="relative mb-3">
          <Search className="absolute left-2.5 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input autoFocus placeholder="Nom ou club" value={q} onChange={(e) => setQ(e.target.value)} className="pl-8" aria-label="Chercher un joueur" />
        </div>
        <div className="overflow-hidden rounded-xl bg-card">
          {list.map((p) => (
            <button key={p.id} className="block w-full text-left active:bg-input" onClick={() => { onPick(p.id); setOpen(false); setQ(''); }}>
              <PlayerRow p={p} right={<span className="text-[15px] text-muted-foreground tabular">{p.cote} M€</span>} />
            </button>
          ))}
          {!list.length && <Row className="text-muted-foreground">Aucun joueur</Row>}
        </div>
      </Sheet>
    </>
  );
}

export function Empty({ children }: { children: React.ReactNode }) {
  return <div className="rounded-xl bg-card px-4 py-10 text-center text-muted-foreground">{children}</div>;
}
