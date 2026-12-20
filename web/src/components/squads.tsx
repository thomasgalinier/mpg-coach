import type { useSquads } from '@/lib/hooks';

/** Choix de l'équipe MPG active (les équipes viennent de la synchro). */
export function SquadPicker({ sq }: { sq: ReturnType<typeof useSquads> }) {
  const cur = sq.current;
  if (sq.items.length < 2) return null;
  return (
    <select aria-label="Équipe" value={cur?.id ?? ''} onChange={(e) => sq.select(e.target.value)}
      className="mb-4 h-11 w-full rounded-md border bg-background px-3 text-base sm:max-w-xs sm:text-sm">
      {sq.items.map((i) => <option key={i.id} value={i.id}>{i.name} ({i.ids.length})</option>)}
    </select>
  );
}
