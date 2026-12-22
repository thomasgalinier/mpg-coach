import { useEffect, useState } from 'react';
import { RefreshCw, X } from 'lucide-react';
import { toast } from 'sonner';
import { api, DEFAULT_RULES, type AuctionPlan, type Draft, type League, type Line, type Player } from '@/lib/api';
import { useDrafts } from '@/lib/hooks';
import { useAsk } from '@/components/ask';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Row, Section } from '@/components/ui/card';
import { Segmented } from '@/components/ui/segmented';
import { Empty, PlayerPicker, PlayerRow, Pos, Status, Stepper } from '@/components/player';
import { RulesEditor } from '@/components/rules';
import { Kpis } from './Tournament';
import { byLine, fmt, LINE_NAMES } from '@/lib/utils';

type Outcome = { won: boolean | null; price: string };
const STYLES = [['prudent', 'Prudent'], ['equilibre', 'Équilibré'], ['agressif', 'Agressif']] as const;

/** Temps restant avant le prochain tour de mercato MPG. */
function countdown(iso?: string, now = Date.now()) {
  if (!iso) return null;
  const m = Math.round((new Date(iso).getTime() - now) / 60000);
  if (m <= 0) return 'tour en cours';
  return m >= 1440 ? `${Math.floor(m / 1440)} j ${Math.floor((m % 1440) / 60)} h` : m >= 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m} min`;
}

export function Auction({ league, players }: { league: League; players: Player[] }) {
  const dr = useDrafts(league);
  const [askNode, ask] = useAsk();
  const d: Draft | undefined = dr.current;
  const [plan, setPlan] = useState<AuctionPlan | null>(null);
  const [bids, setBids] = useState<Record<string, number>>({});
  const [out, setOut] = useState<Record<string, Outcome>>({});
  const [busy, setBusy] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [now, setNow] = useState(Date.now());
  const byId = new Map(players.map((p) => [p.id, p]));
  const setD = (nd: Draft) => dr.save(nd);

  const sync = async (quiet = false) => {
    setSyncing(true);
    try {
      const r = await api.mpgSync();
      await dr.reload();
      if (!quiet) toast.success(r.drafts.length ? `${r.drafts.length} draft(s) synchronisée(s) avec MPG` : 'Aucun mercato en cours sur MPG');
    } catch (e) {
      if (!quiet) toast.error((e as Error).message);
    } finally {
      setSyncing(false);
    }
  };
  // draft MPG : rafraîchie toutes les 2 minutes tant que l'onglet est visible
  useEffect(() => {
    if (!d?.mpg) return;
    const t = setInterval(() => { setNow(Date.now()); if (document.visibilityState === 'visible') sync(true); }, 120000);
    return () => clearInterval(t);
  }, [d?.id, d?.mpg]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!d) {
    return (
      <div className="max-w-xl">
        {askNode}
        <Empty>{dr.ready ? 'Aucune draft suivie. Synchronise ton mercato MPG, ou crées-en une à la main.' : 'Chargement…'}</Empty>
        <div className="mt-3 flex gap-2">
          <Button className="flex-1" disabled={syncing} onClick={() => sync()}><RefreshCw className={syncing ? 'animate-spin' : ''} /> Synchroniser avec MPG</Button>
          <Button variant="secondary" onClick={async () => { const n = await ask('Nom de la draft', 'Ma draft'); if (n) dr.create(n); }}>Nouvelle draft</Button>
        </div>
      </div>
    );
  }
  const rules = d.rules ?? DEFAULT_RULES;
  const spent = d.owned.reduce((s, o) => s + (o.price ?? 0), 0);
  const left = d.budget - spent;
  const next = countdown(d.nextTurn, now);

  const run = async () => {
    setBusy(true);
    try {
      const p = await api.auction(league, {
        managers: d.managers, budget: d.budget, budgetLeft: left, style: d.style, rules,
        owned: d.owned.map((o) => o.id), unavailable: d.taken.map((t) => t.id), taken: d.taken, draft: d.id,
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
    // seulement les prix des autres : les miens viennent de mes mises
    const sales = lost.filter((l) => l.price).map((l) => ({ playerId: l.id, price: l.price! }));
    if (sales.length) await api.sales(league, { leagueSize: d.managers, draft: d.id, sales }).catch(() => undefined);
    const nextD: Draft = { ...d, round: d.round + 1, owned: [...d.owned, ...won], taken: [...d.taken, ...lost] };
    setD(nextD);
    setPlan(null);
    toast.success(`${won.length} gagné(s), ${lost.length} perdu(s). Prêt pour le tour ${nextD.round}.`);
  };

  const total = plan ? plan.bids.reduce((s, b) => s + (bids[b.player.id] ?? 0), 0) : 0;
  const setO = (id: string, v: Partial<Outcome>) => setOut({ ...out, [id]: { ...(out[id] ?? { won: null, price: '' }), ...v } });

  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <div>
        {askNode}
        <div className="mb-3 flex items-center gap-2">
          <Select value={d.id} onValueChange={dr.select}>
            <SelectTrigger aria-label="Draft" className="min-w-0 flex-1"><SelectValue /></SelectTrigger>
            <SelectContent>{dr.items.map((x) => <SelectItem key={x.id} value={x.id}>{x.name}{x.mpg ? ' · MPG' : ''}</SelectItem>)}</SelectContent>
          </Select>
          <Button variant="secondary" disabled={syncing} onClick={() => sync()} aria-label="Synchroniser avec MPG"><RefreshCw className={syncing ? 'animate-spin' : ''} /> MPG</Button>
        </div>
        <p className="text-[15px] text-muted-foreground">Chaque tour, tu remets une liste « joueur → mise » et la plus haute mise gagne. L'algo estime le prix de marché selon la concurrence et tes ventes passées, puis répartit ton budget.</p>
        <div className="mt-4 rounded-xl bg-primary p-4 text-primary-foreground">
          <div className="text-[13px] opacity-90">Tour {d.round} · {d.owned.length} joueurs{next ? ` · prochain tour : ${next}` : ''}</div>
          <div className="text-[34px] font-bold leading-tight tabular">{left} M€</div>
          <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-black/15"><div className="h-full bg-white" style={{ width: `${Math.min(100, (spent / d.budget) * 100)}%` }} /></div>
          <div className="mt-1 text-[13px] opacity-90">restants sur {d.budget} M€{d.syncedAt ? ` · synchro ${new Date(d.syncedAt).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}` : ''}</div>
        </div>
        <Section title="Ligue">
          <Row className="justify-between"><span>Managers</span><Stepper label="managers" value={d.managers} step={2} min={2} max={10} onChange={(managers) => setD({ ...d, managers })} /></Row>
          <Row className="justify-between"><span>Budget de départ</span><Stepper label="budget" value={d.budget} step={10} min={100} max={2000} onChange={(budget) => setD({ ...d, budget })} /></Row>
          <Row className="flex-col items-stretch gap-2"><span>Style</span><Segmented label="Style" value={d.style} onChange={(style) => setD({ ...d, style })} options={STYLES} /></Row>
        </Section>
        <RulesEditor rules={rules} set={(r) => setD({ ...d, rules: r })} defaults={DEFAULT_RULES} />
        <Section title="Mon effectif">
          {d.owned.map((o) => {
            const p = byId.get(o.id);
            return p ? <PlayerRow key={o.id} p={p} right={<span className="flex items-center gap-1 font-semibold tabular">{o.price != null ? `${o.price} M€` : ''}<button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center font-normal text-muted-foreground" onClick={() => setD({ ...d, owned: d.owned.filter((x) => x.id !== o.id) })}><X className="size-5" /></button></span>} /> : null;
          })}
          {!d.owned.length && <Row className="text-muted-foreground">Aucun joueur pour l'instant</Row>}
        </Section>
        <Section title={`Pris par d'autres · ${d.taken.length}`} footer={d.mpg ? "Rempli par la synchro MPG : ces joueurs ne sont plus proposés. Tu peux en ajouter à la main entre deux synchros." : "Ajoute les joueurs partis ailleurs : ils ne seront plus proposés."}>
          {d.taken.map((t) => {
            const p = byId.get(t.id);
            return p ? <PlayerRow key={t.id} p={p} sub={t.by || t.price != null ? [t.by, t.price != null ? `${t.price} M€` : null].filter(Boolean).join(' · ') : undefined} right={<button aria-label={`Retirer ${p.name}`} className="grid size-11 place-items-center text-muted-foreground" onClick={() => setD({ ...d, taken: d.taken.filter((x) => x.id !== t.id) })}><X className="size-5" /></button>} /> : null;
          })}
          <PlayerPicker players={players} label="Joueur parti ailleurs" exclude={[...d.taken.map((t) => t.id), ...d.owned.map((o) => o.id)]} onPick={(id) => setD({ ...d, taken: [...d.taken, { id }] })} />
        </Section>
        <div className="mt-5 flex gap-2">
          <Button size="lg" className="flex-1" onClick={run} disabled={busy || !players.length}>{busy ? 'Calcul…' : `Préparer le tour ${d.round}`}</Button>
          <Button size="lg" variant="secondary" onClick={async () => { const n = await ask('Nom de la draft', 'Ma draft'); if (n) { dr.create(n); setPlan(null); } }}>Nouvelle</Button>
          <Button size="lg" variant="ghost" aria-label="Supprimer la draft" onClick={dr.remove}><X /></Button>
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
                      <div className="text-[13px] text-muted-foreground tabular">{b.player.club} · cote {b.player.cote} · marché ≈ {b.marketPrice}{b.winProb != null && ` · ~${Math.round(b.winProb * 100)} % de chances à ${b.bid}`} · note {fmt(b.player.avgNote)} <Status p={b.player} /></div>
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
        <p className="mt-3 px-4 text-[13px] text-muted-foreground">Le plan vise le minimum plus 1 défenseur et 1 milieu, si la taille maximum de la ligue le permet (lue sur MPG à la synchro), choisis comme les autres pour leur valeur au prix estimé. En simulation, ces 2 remplaçants rapportent 0,02 point par match et évitent un quart des Rotaldos ; au-delà de 20 joueurs, plus de gain mesurable.</p>
      </div>
    </div>
  );
}
