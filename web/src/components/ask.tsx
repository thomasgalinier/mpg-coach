import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Sheet } from '@/components/ui/sheet';

/** Demande un nom dans une feuille (remplace window.prompt, illisible sur mobile). */
export function useAsk() {
  const [st, setSt] = useState<{ title: string; value: string; done: (v: string | null) => void } | null>(null);
  const ask = (title: string, value = '') => new Promise<string | null>((done) => setSt({ title, value, done }));
  const close = (v: string | null) => { st?.done(v); setSt(null); };
  const node = st && (
    <Sheet open onOpenChange={(o) => !o && close(null)} title={st.title}>
      <form className="space-y-4 pt-2" onSubmit={(e) => { e.preventDefault(); close(st.value.trim() || null); }}>
        <Input autoFocus aria-label={st.title} maxLength={60} value={st.value} onChange={(e) => setSt({ ...st, value: e.target.value })} className="h-12 text-base" />
        <Button type="submit" size="lg" className="w-full" disabled={!st.value.trim()}>Enregistrer</Button>
      </form>
    </Sheet>
  );
  return [node, ask] as const;
}
