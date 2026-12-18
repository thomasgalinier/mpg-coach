import { useState } from 'react';
import { X } from 'lucide-react';
import { toast } from 'sonner';
import { api, TOURNAMENT_RULES, type League, type Player, type Rules } from '@/lib/api';
import { useStored } from '@/lib/hooks';
import { Button } from '@/components/ui/button';
import { Card, Row, Section } from '@/components/ui/card';
import { Empty, PlayerPicker, PlayerRow, Stepper } from '@/components/player';
import { RulesEditor } from '@/components/rules';
import { byLine, fmt, LINE_NAMES } from '@/lib/utils';
import { useAsk } from '@/components/ask';

type Result = Awaited<ReturnType<typeof api.tournament>>;

export function Kpis({ items }: { items: [string, string][] }) {
  return (
    <Card className="grid grid-cols-3 divide-x divide-border">
      {items.map(([v, l]) => (
        <div key={l} className="px-3 py-3 text-center">
          <div className="text-[28px] font-bold leading-none tracking-tight tabular">{v}</div>
          <div className="mt-1 text-[12px] text-muted-foreground">{l}</div>
        </div>
      ))}
    </Card>
  );
}

export function Tournament({ league, players, saveAs }: { league: League; players: Player[]; saveAs: (name: string, ids: string[]) => void }) {
  const [askNode, ask] = useAsk();
  const [budget, setBudget] = useStored(`t-budget-${league}`, 250);
  const [rules, setRules] = useStored<Rules>(`t-rules-${league}`, TOURNAMENT_RULES);
  const [maxPerClub, setMaxPerClub] = useStored(`t-club-${league}`, 3);
  const [locked, setLocked] = useStored<string[]>(`t-locked-${league}`, []);
  const [excluded, setExcluded] = useStored<string[]>(`t-excl-${league}`, []);
  const [res, setRes] = useState<Result | null>(null);
  const [busy, setBusy] = useState(false);
  const byId = new Map(players.map((p) => [p.id, p]));

  const run = async () => {
    setBusy(true);
    try {
      setRes(await api.tournament(league, { budget, rules, locked, excluded, maxPerClub }));
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const chips = (ids: string[], set: (v: string[]) => void) =>
    ids.map((id) => {
      const p = byId.get(id);
      return p ? <PlayerRow key={id} p={p} right={<button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center text-muted-foreground" onClick={() => set(ids.filter((x) => x !== id))}><X className="size-5" /></button>} /> : null;
    });

  return (
    <div className="grid gap-6 lg:grid-cols-2 [&>*]:min-w-0">
      {askNode}
      <div>
        <p className="text-[15px] text-muted-foreground">Chaque joueur coûte sa cote MPG (règles du tournoi : 250 M€, 18 joueurs et 3 par club au maximum). L'algorithme cherche l'effectif qui rapporte le plus sous ton budget, en respectant les postes.</p>
        <Section title="Budget">
          <Row className="justify-between"><span>Budget</span><Stepper label="budget" value={budget} step={10} min={50} max={2000} onChange={setBudget} /></Row>
          <Row className="justify-between"><span>Max par club <span className="text-[13px] text-muted-foreground">(0 = libre)</span></span><Stepper label="max par club" value={maxPerClub} min={0} max={10} onChange={setMaxPerClub} /></Row>
        </Section>
        <RulesEditor rules={rules} set={setRules} defaults={TOURNAMENT_RULES} />
        <Section title="Joueurs imposés">
          {chips(locked, setLocked)}
          <PlayerPicker players={players} label="Imposer un joueur" exclude={[...locked, ...excluded]} onPick={(id) => setLocked([...locked, id])} />
        </Section>
        <Section title="Joueurs exclus">
          {chips(excluded, setExcluded)}
          <PlayerPicker players={players} label="Exclure un joueur" exclude={[...locked, ...excluded]} onPick={(id) => setExcluded([...excluded, id])} />
        </Section>
        <Button size="lg" className="mt-5 w-full" onClick={run} disabled={busy || !players.length}>{busy ? 'Calcul…' : "Calculer l'équipe"}</Button>
      </div>
      <div className="lg:sticky lg:top-20 lg:self-start">
        {!res && <Empty>Règle le budget et les postes, puis lance le calcul.</Empty>}
        {res && !res.feasible && <Empty>Aucune équipe possible avec ces contraintes. Augmente le budget ou baisse les minimums.</Empty>}
        {res?.feasible && (
          <>
            <Kpis items={[[String(res.totalCost), 'M€ dépensés'], [String(res.leftover), 'M€ restants'], [fmt(res.totalValue, 1), 'valeur totale']]} />
            {byLine(res.players, (p) => p.line, (p) => p.cost ?? 0).map(([line, group]) => (
              <Section key={line} title={`${LINE_NAMES[line]} · ${group.length}`}>
                {group.map((p) => <PlayerRow key={p.id} p={p} right={<span className="font-semibold tabular">{p.cost} M€</span>} />)}
              </Section>
            ))}
            <Button variant="tinted" size="lg" className="mt-3 w-full" onClick={async () => { const n = await ask('Nom de cette équipe', 'Tournoi'); if (n) { saveAs(n, res.players.map((p) => p.id)); toast.success(`« ${n} » enregistrée, va voir la compo`); } }}>Enregistrer comme effectif</Button>
          </>
        )}
      </div>
    </div>
  );
}
