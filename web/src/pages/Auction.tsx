import { useState } from 'react';
import { X } from 'lucide-react';
import { toast } from 'sonner';
import { api, DEFAULT_RULES, type AuctionPlan, type League, type Line, type Player, type Rules } from '@/lib/api';
import { useStored } from '@/lib/hooks';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Row, Section } from '@/components/ui/card';
import { Segmented } from '@/components/ui/segmented';
import { Empty, PlayerPicker, PlayerRow, Pos, Status, Stepper } from '@/components/player';
import { RulesEditor } from '@/components/rules';
import { Kpis } from './Tournament';
import { byLine, fmt, LINE_NAMES } from '@/lib/utils';

type Style = 'prudent' | 'equilibre' | 'agressif';
interface Draft {
  managers: number;
  budget: number;
  style: Style;
  rules: Rules;
  round: number;
  owned: { id: string; price: number }[];
  taken: { id: string; price?: number }[];
}
const fresh = (): Draft => ({ managers: 8, budget: 500, style: 'equilibre', rules: DEFAULT_RULES, round: 1, owned: [], taken: [] });
type Outcome = { won: boolean | null; price: string };
const STYLES = [['prudent', 'Prudent'], ['equilibre', 'Équilibré'], ['agressif', 'Agressif']] as const;

export function Auction({ league, players, setSquad }: { league: League; players: Player[]; setSquad: (ids: string[]) => void }) {
  const [d, setD] = useStored<Draft>(`draft-${league}`, fresh());
  const [plan, setPlan] = useState<AuctionPlan | null>(null);
  const [bids, setBids] = useState<Record<string, number>>({});
  const [out, setOut] = useState<Record<string, Outcome>>({});
  const [busy, setBusy] = useState(false);
  const byId = new Map(players.map((p) => [p.id, p]));
  const spent = d.owned.reduce((s, o) => s + o.price, 0);
  const left = d.budget - spent;

  const run = async () => {
    setBusy(true);
    try {
      const p = await api.auction(league, {
        managers: d.managers, budget: d.budget, budgetLeft: left, style: d.style, rules: d.rules,
        owned: d.owned.map((o) => o.id), unavailable: d.taken.map((t) => t.id),
      });
      setPlan(p);
      setBids(Object.fromEntries(p.bids.map((b) => [b.player.id, b.bid])));
      setOut({});
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const applyRound = async () => {
    if (!plan) return;
    const won: Draft['owned'] = [];
    const lost: Draft['taken'] = [];
    for (const b of plan.bids) {
      const o = out[b.player.id];
      if (o?.won === true) won.push({ id: b.player.id, price: bids[b.player.id] });
      if (o?.won === false) lost.push({ id: b.player.id, price: o.price ? +o.price : undefined });
    }
    const sales = [...won.map((w) => ({ playerId: w.id, price: w.price })), ...lost.filter((l) => l.price).map((l) => ({ playerId: l.id, price: l.price! }))];
    if (sales.length) await api.sales(league, { leagueSize: d.managers, sales }).catch(() => undefined);
    const next = { ...d, round: d.round + 1, owned: [...d.owned, ...won], taken: [...d.taken, ...lost] };
    setD(next);
    setSquad(next.owned.map((o) => o.id));
    setPlan(null);
    toast.success(`${won.length} gagné(s), ${lost.length} perdu(s). Prêt pour le tour ${next.round}.`);
  };

  const total = plan ? plan.bids.reduce((s, b) => s + (bids[b.player.id] ?? 0), 0) : 0;
  const setO = (id: string, v: Partial<Outcome>) => setOut({ ...out, [id]: { ...(out[id] ?? { won: null, price: '' }), ...v } });

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <div>
        <p className="text-[15px] text-muted-foreground">Chaque tour, tu remets une liste « joueur → mise » et la plus haute mise gagne. L'algo estime le prix de marché selon la concurrence et tes ventes passées, puis répartit ton budget.</p>
        <div className="mt-4 rounded-xl bg-primary p-4 text-primary-foreground">
          <div className="text-[13px] opacity-90">Tour {d.round} · {d.owned.length} joueurs gagnés</div>
          <div className="text-[34px] font-bold leading-tight tabular">{left} M€</div>
          <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-black/15"><div className="h-full bg-white" style={{ width: `${Math.min(100, (spent / d.budget) * 100)}%` }} /></div>
          <div className="mt-1 text-[13px] opacity-90">restants sur {d.budget} M€</div>
        </div>
        <Section title="Ligue">
          <Row className="justify-between"><span>Managers</span><Stepper label="managers" value={d.managers} step={2} min={2} max={10} onChange={(managers) => setD({ ...d, managers })} /></Row>
          <Row className="justify-between"><span>Budget de départ</span><Stepper label="budget" value={d.budget} step={10} min={100} max={2000} onChange={(budget) => setD({ ...d, budget })} /></Row>
          <Row className="flex-col items-stretch gap-2"><span>Style</span><Segmented label="Style" value={d.style} onChange={(style) => setD({ ...d, style })} options={STYLES} /></Row>
        </Section>
        <RulesEditor rules={d.rules} set={(rules) => setD({ ...d, rules })} defaults={DEFAULT_RULES} />
        <Section title="Mon effectif">
          {d.owned.map((o) => {
            const p = byId.get(o.id);
            return p ? <PlayerRow key={o.id} p={p} right={<span className="flex items-center gap-1 font-semibold tabular">{o.price} M€<button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center font-normal text-muted-foreground" onClick={() => setD({ ...d, owned: d.owned.filter((x) => x.id !== o.id) })}><X className="size-5" /></button></span>} /> : null;
          })}
          {!d.owned.length && <Row className="text-muted-foreground">Aucun joueur pour l'instant</Row>}
        </Section>
        <Section title="Pris par d'autres" footer="Ajoute les joueurs partis ailleurs : ils ne seront plus proposés.">
          {d.taken.map((t) => {
            const p = byId.get(t.id);
            return p ? <PlayerRow key={t.id} p={p} right={<button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center text-muted-foreground" onClick={() => setD({ ...d, taken: d.taken.filter((x) => x.id !== t.id) })}><X className="size-5" /></button>} /> : null;
          })}
          <PlayerPicker players={players} label="Joueur parti ailleurs" exclude={[...d.taken.map((t) => t.id), ...d.owned.map((o) => o.id)]} onPick={(id) => setD({ ...d, taken: [...d.taken, { id }] })} />
        </Section>
        <div className="mt-5 flex gap-2">
          <Button size="lg" className="flex-1" onClick={run} disabled={busy || !players.length}>{busy ? 'Calcul…' : `Préparer le tour ${d.round}`}</Button>
          <Button size="lg" variant="secondary" onClick={() => { setD(fresh()); setPlan(null); }}>Nouvelle draft</Button>
        </div>
      </div>

      <div className="lg:sticky lg:top-20 lg:self-start">
        {!plan && <Empty>Prépare le tour pour obtenir ta liste de mises.</Empty>}
        {plan && !plan.feasible && <Empty>Impossible de compléter l'effectif avec {left} M€ aux prix estimés. Passe en style prudent ou assouplis les règles.</Empty>}
        {plan?.feasible && (
          <>
            <Kpis items={[[String(plan.bids.length), 'mises'], [String(total), 'M€ engagés'], [String(left - total), 'M€ réserve']]} />
            {byLine(plan.bids, (b) => b.player.line, (b) => b.bid).map(([line, group], gi, groups) => (
            <Section key={line} title={`${LINE_NAMES[line]} · ${group.length}`} footer={gi === groups.length - 1 ? "Ajuste une mise, puis indique le résultat du tour. Si tu perds, note le prix gagnant : l'algo apprend des vrais prix." : undefined}>
              {group.map((b) => {
                const o = out[b.player.id];
                return (
                  <Row key={b.player.id} className="flex-wrap">
                    <Pos p={b.player} />
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-medium">{b.player.name}</div>
                      <div className="text-[13px] text-muted-foreground tabular">{b.player.club} · cote {b.player.cote} · marché ≈ {b.marketPrice} · note {fmt(b.player.avgNote)} <Status p={b.player} /></div>
                    </div>
                    <div className="flex w-full items-center gap-2 sm:w-auto">
                      <Input type="number" inputMode="numeric" className="w-20 text-right" aria-label={`Mise pour ${b.player.name}`} min={b.player.cote} value={bids[b.player.id] ?? b.bid} onChange={(e) => setBids({ ...bids, [b.player.id]: +e.target.value })} />
                      <Segmented label={`Résultat pour ${b.player.name}`} value={o?.won === true ? 'won' : o?.won === false ? 'lost' : 'none'} onChange={(v) => setO(b.player.id, { won: v === 'won' ? true : v === 'lost' ? false : null })}
                        options={[['none', '–'], ['won', 'Gagné'], ['lost', 'Perdu']] as const} />
                      {o?.won === false && <Input type="number" inputMode="numeric" className="w-24" placeholder="Prix" aria-label="Prix du gagnant" value={o.price} onChange={(e) => setO(b.player.id, { price: e.target.value })} />}
                    </div>
                  </Row>
                );
              })}
            </Section>
            ))}
            <Button className="mt-3 w-full" onClick={applyRound}>Valider le tour</Button>
            <Section title="Plans B">
              {(Object.entries(plan.backups) as [Line, AuctionPlan['backups'][Line]][]).filter(([, v]) => v?.length).map(([l, v]) => (
                <Row key={l} className="flex-col items-start gap-0.5">
                  <span className="text-[13px] text-muted-foreground">{LINE_NAMES[l]}</span>
                  <span className="text-[15px]">{v.map((x) => `${x.player.name} (${x.bid})`).join(' · ')}</span>
                </Row>
              ))}
            </Section>
          </>
        )}
        <p className="mt-3 px-4 text-[13px] text-muted-foreground">Le plan vise le minimum plus 1 défenseur et 1 milieu, choisis comme les autres pour leur valeur au prix estimé. En simulation, ces 2 remplaçants rapportent 0,02 point par match et évitent un quart des Rotaldos ; au-delà de 20 joueurs, plus de gain mesurable.</p>
      </div>
    </div>
  );
}
