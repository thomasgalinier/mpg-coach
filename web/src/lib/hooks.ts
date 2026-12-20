import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { api, DEFAULT_RULES, type Draft, type League, type Squad } from '@/lib/api';

/** État gardé dans le navigateur (localStorage), relu quand la clé change. */
export function useStored<T>(key: string, init: T): [T, (v: T) => void] {
  const read = (): T => {
    try {
      const v = localStorage.getItem(key);
      return v ? (JSON.parse(v) as T) : init;
    } catch {
      return init;
    }
  };
  const [v, set] = useState<T>(read);
  useEffect(() => set(read()), [key]); // eslint-disable-line react-hooks/exhaustive-deps
  return [
    v,
    (nv: T) => {
      set(nv);
      try {
        localStorage.setItem(key, JSON.stringify(nv));
      } catch {
        /* quota ou mode privé */
      }
    },
  ];
}

/** Charge une ressource async et la recharge quand les dépendances changent. */
export function useLoad<T>(fn: () => Promise<T>, deps: unknown[]) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [n, setN] = useState(0);
  useEffect(() => {
    let alive = true;
    setLoading(true);
    setError(null);
    fn()
      .then((d) => alive && setData(d))
      .catch((e) => alive && setError(e.message))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [...deps, n]); // eslint-disable-line react-hooks/exhaustive-deps
  return { data, error, loading, reload: () => setN((x) => x + 1) };
}

/** Effectifs nommés, stockés en base (API). Seul l'effectif affiché par championnat est gardé dans le navigateur. */
export function useSquads(league: League) {
  const [all, setAll] = useState<Squad[]>([]);
  const [ready, setReady] = useState(false);
  const [curId, setCur] = useStored<string>(`squad-current-${league}`, '');
  const reload = () => api.squads().then((v) => { setAll(v); setReady(true); }).catch((e) => toast.error(e.message));
  useEffect(() => { reload(); }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const items = all.filter((s) => s.league === league);
  const cur: Squad | undefined = items.find((s) => s.id === curId) ?? items[0];
  const save = (s: Squad) => {
    setAll((a) => (a.some((x) => x.id === s.id) ? a.map((x) => (x.id === s.id ? s : x)) : [...a, s]));
    api.saveSquad(s).catch((e) => { toast.error(e.message); reload(); });
  };
  const create = (name: string, ids: string[] = [], tournament = false) => {
    const s: Squad = { id: Date.now().toString(36), league, name, ids, tournament };
    save(s);
    setCur(s.id);
  };
  return {
    all, items, current: cur, ready, reload,
    squad: cur?.ids ?? [],
    // pas d'effectif encore : le premier ajout crée « Mon équipe »
    setSquad: (ids: string[]) => (cur ? save({ ...cur, ids }) : create('Mon équipe', ids)),
    select: setCur,
    setBonuses: (bonuses: Record<string, number>) => cur && save({ ...cur, bonuses }),
    setTournament: (tournament: boolean) => cur && save({ ...cur, tournament }),
    rename: (name: string) => { if (cur) { save({ ...cur, name }); toast.success('Équipe renommée'); } },
    create,
    remove: () => {
      if (!cur) return;
      setAll((a) => a.filter((x) => x.id !== cur.id));
      toast.success(`Équipe « ${cur.name} » supprimée`);
      api.deleteSquad(cur.id).catch((e) => { toast.error(e.message); reload(); });
    },
  };
}

export const freshDraft = (league: League, name = 'Ma draft'): Draft =>
  ({ id: Date.now().toString(36), league, name, managers: 8, budget: 500, style: 'equilibre', rules: DEFAULT_RULES, round: 1, owned: [], taken: [] });

/** Drafts suivies, stockées en base (saisies à la main ou synchronisées depuis MPG). Seule la draft affichée est gardée dans le navigateur. */
export function useDrafts(league: League) {
  const [all, setAll] = useState<Draft[]>([]);
  const [ready, setReady] = useState(false);
  const [curId, setCur] = useStored<string>(`draft-current-${league}`, '');
  const reload = () => api.drafts().then((v) => { setAll(v); setReady(true); return v; }).catch((e) => { toast.error(e.message); return [] as Draft[]; });
  useEffect(() => {
    reload().then((v) => {
      // ancien brouillon gardé dans le navigateur : repris une fois en base
      try {
        const old = localStorage.getItem(`draft-${league}`);
        if (!old || v.some((d) => d.league === league)) return;
        const o = JSON.parse(old);
        const d: Draft = { ...freshDraft(league, 'Ma draft'), ...o, taken: (o.taken ?? []).map((t: Draft['taken'][number]) => t), league };
        setAll((a) => [...a, d]);
        setCur(d.id);
        api.saveDraft(d).then(() => localStorage.removeItem(`draft-${league}`)).catch(() => undefined);
      } catch { /* brouillon illisible : ignoré */ }
    });
  }, [league]); // eslint-disable-line react-hooks/exhaustive-deps

  const items = all.filter((d) => d.league === league);
  const current: Draft | undefined = items.find((d) => d.id === curId) ?? items[0];
  const save = (d: Draft) => {
    setAll((a) => (a.some((x) => x.id === d.id) ? a.map((x) => (x.id === d.id ? d : x)) : [...a, d]));
    api.saveDraft(d).catch((e) => { toast.error(e.message); reload(); });
  };
  return {
    items, current, ready, reload, select: setCur, save,
    create: (name: string) => { const d = freshDraft(league, name); save(d); setCur(d.id); },
    remove: () => {
      if (!current) return;
      setAll((a) => a.filter((x) => x.id !== current.id));
      toast.success(`Draft « ${current.name} » supprimée`);
      api.deleteDraft(current.id).catch((e) => { toast.error(e.message); reload(); });
    },
  };
}
