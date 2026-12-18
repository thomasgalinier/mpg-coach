import { useRef, useState } from 'react';
import { FileUp, RefreshCw } from 'lucide-react';
import { toast } from 'sonner';
import { api, type League } from '@/lib/api';
import { useStored } from '@/lib/hooks';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Row, Section } from '@/components/ui/card';

export function Data({ league, onChange }: { league: League; onChange: () => void }) {
  const [key, setKey] = useStored('mpg-admin-key', '');
  const [file, setFile] = useState<File | null>(null);
  const [out, setOut] = useState('');
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const go = async (fn: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try {
      setOut(JSON.stringify(await fn(), null, 2));
      toast.success(ok);
      onChange();
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="max-w-xl">
      <div>
        <Section title="Accès" footer="La clé admin protège l'import et le rafraîchissement (variable ADMIN_KEY du serveur).">
          <Row><label htmlFor="key" className="w-24 shrink-0">Clé admin</label><Input id="key" type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} className="bg-transparent px-0" placeholder="Requise si définie" /></Row>
        </Section>
        <Section title="Import manuel" footer="Facultatif : le serveur charge déjà joueurs, cotes, blessures, classement et calendrier depuis MPG Stats au démarrage puis deux fois par jour. Fichier xlsx, csv ou json ; fais un aperçu avant d'importer.">
          <Row className="cursor-pointer text-link" role="button" tabIndex={0} onClick={() => input.current?.click()} onKeyDown={(e) => e.key === 'Enter' && input.current?.click()}>
            <FileUp className="size-5" /> {file ? file.name : 'Choisir un fichier (xlsx, csv, json)'}
          </Row>
          <input ref={input} type="file" hidden accept=".xlsx,.xls,.csv,.json" onChange={(e) => setFile(e.target.files?.[0] ?? null)} />
        </Section>
        <div className="mt-3 grid grid-cols-2 gap-2">
          <Button variant="secondary" disabled={!file || busy} onClick={() => go(() => api.importFile(league, file!, true), 'Aperçu prêt')}>Aperçu</Button>
          <Button disabled={!file || busy} onClick={() => go(() => api.importFile(league, file!, false), 'Joueurs importés')}>Importer</Button>
        </div>
        <Section title="Données MPG et actus" footer="Recharge joueurs, cotes, blessures, classement et calendrier depuis MPG Stats, puis les actus. Le serveur le fait aussi tout seul.">
          <Row className="cursor-pointer text-link" role="button" tabIndex={0} onClick={() => !busy && go(() => api.refresh(league), 'Données rafraîchies')}>
            <RefreshCw className={busy ? 'size-5 animate-spin' : 'size-5'} /> Rafraîchir maintenant
          </Row>
        </Section>
        {out && <pre className="mt-4 max-h-80 overflow-auto rounded-xl bg-card p-4 text-[12px]">{out}</pre>}
      </div>
    </div>
  );
}
