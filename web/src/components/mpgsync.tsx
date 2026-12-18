import { useEffect, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { toast } from 'sonner';
import { api } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Row, Section } from '@/components/ui/card';

/**
 * Synchro des équipes MPG. MPG n'accepte plus la connexion par mot de passe : un favori, lancé sur
 * mpg.football, lit le jeton du site et revient ici avec `#mpg=<jeton>`. On peut aussi coller le jeton.
 */
export function MpgSync({ onDone }: { onDone: () => void }) {
  const [token, setToken] = useState('');
  const [busy, setBusy] = useState(false);
  const bookmarklet = `javascript:(()=>{const t=Object.entries(localStorage).filter(([k])=>k.startsWith('@@auth0spajs@@')&&!k.includes('@@user@@')).map(([,v])=>JSON.parse(v).body?.access_token).find(Boolean);if(!t)return alert('Connectez-vous sur mpg.football puis relancez le favori');location.href='${location.origin}/#mpg='+t})()`;

  const sync = async (t: string) => {
    setBusy(true);
    try {
      const r = await api.mpgSync(t.trim());
      const n = r.imported.length;
      toast.success(n ? `${n} équipe(s) MPG importée(s)` : 'Aucune équipe MPG à importer');
      r.imported.filter((i) => i.unknown).forEach((i) => toast.warning(`${i.name} : ${i.unknown} joueur(s) introuvable(s) dans les données`));
      if (r.skipped.length) toast.info(`Non importés : ${r.skipped.map((s) => `${s.name} (${s.why})`).join(', ')}`);
      setToken('');
      onDone();
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  // retour du favori : le jeton arrive dans l'ancre, on l'efface tout de suite de l'URL
  useEffect(() => {
    const m = location.hash.match(/^#mpg=([\w.-]+)$/);
    if (!m) return;
    history.replaceState(null, '', `${location.pathname}#equipes`);
    sync(m[1]);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <Section title="Synchro MPG" footer="Glissez le bouton dans vos favoris, puis cliquez-le sur mpg.football une fois connecté : vos équipes de tournoi et de ligue arrivent ici, avec le stock d'atouts déjà saisi conservé. Le jeton MPG n'est pas gardé.">
      <Row>
        <a ref={(a) => a?.setAttribute('href', bookmarklet)} onClick={(e) => { e.preventDefault(); toast.info('Glissez ce bouton dans la barre de favoris'); }}
          className="text-link font-medium">⭐ Envoyer à MPG coach</a>
      </Row>
      <Row>
        <Input aria-label="Jeton MPG" placeholder="ou collez le jeton MPG" value={token} onChange={(e) => setToken(e.target.value)} className="bg-transparent px-0" />
        <Button size="sm" disabled={!token.trim() || busy} onClick={() => sync(token)}><RefreshCw className={busy ? 'animate-spin' : ''} /> Importer</Button>
      </Row>
    </Section>
  );
}
