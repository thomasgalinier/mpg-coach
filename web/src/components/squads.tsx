import { toast } from 'sonner';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import type { useSquads } from '@/lib/hooks';
import { useAsk } from '@/components/ask';
import { Button } from '@/components/ui/button';

/** Choix de l'équipe active + création / renommage / suppression. */
export function SquadPicker({ sq }: { sq: ReturnType<typeof useSquads> }) {
  const [node, ask] = useAsk();
  const cur = sq.current;
  return (
    <div className="mb-4 flex items-center gap-2">
      <select
        aria-label="Équipe"
        value={cur?.id ?? ''}
        onChange={(e) => sq.select(e.target.value)}
        disabled={!cur}
        className="h-11 min-w-0 flex-1 rounded-md border bg-background px-3 text-base sm:max-w-xs sm:text-sm"
      >
        {!cur && <option value="">{sq.ready ? 'Aucune équipe' : 'Chargement…'}</option>}
        {sq.items.map((i) => <option key={i.id} value={i.id}>{i.name} ({i.ids.length})</option>)}
      </select>
      <Button variant="secondary" size="icon" className="size-11 shrink-0" aria-label="Nouvelle équipe" onClick={async () => { const n = await ask('Nom de la nouvelle équipe'); if (n) { sq.create(n); toast.success(`Équipe « ${n} » créée`); } }}><Plus /></Button>
      <Button variant="secondary" size="icon" className="size-11 shrink-0" aria-label="Renommer" disabled={!cur} onClick={async () => { const n = await ask('Renommer l’équipe', cur?.name); if (n) sq.rename(n); }}><Pencil /></Button>
      <Button variant="secondary" size="icon" className="size-11 shrink-0" aria-label="Supprimer" disabled={!cur}
        onClick={() => cur && confirm(`Supprimer « ${cur.name} » ?`) && sq.remove()}><Trash2 /></Button>
      {node}
    </div>
  );
}
