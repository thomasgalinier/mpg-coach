import { useEffect, useState } from 'react';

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
