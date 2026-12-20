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
 * Le serveur garde le jeton jusqu'à son expiration (30 jours) : ensuite « Synchroniser » suffit, depuis le téléphone.
 */
export function MpgSync({ onDone }: { onDone: () => void }) {
  const [token, setToken] = useState('');
  const [busy, setBusy] = useState(false);
  // expiration du jeton gardé sur le serveur (secondes Unix)
  const [exp, setExp] = useState<number | null>(null);
  const refresh = () => api.me().then((u) => setExp(u.mpgTokenExp)).catch(() => {});
  useEffect(() => { refresh(); }, []);
  const bookmarklet = `javascript:(()=>{const t=Object.entries(localStorage).filter(([k])=>k.startsWith('@@auth0spajs@@')&&!k.includes('@@user@@')).map(([,v])=>JSON.parse(v).body?.access_token).find(Boolean);if(!t)return alert('Connectez-vous sur mpg.football puis relancez le favori');location.href='${location.origin}/#mpg='+t})()`;

  const sync = async (t?: string) => {
    setBusy(true);
    try {
      const r = await api.mpgSync(t?.trim());
      const n = r.imported.length;
      toast.success(n ? `${n} équipe(s) MPG importée(s)` : 'Aucune équipe MPG à importer');
      if (r.drafts?.length) toast.success(`${r.drafts.length} draft(s) suivie(s) : ${r.drafts.map((d) => `${d.name} (tour ${d.round})`).join(', ')}`);
      r.imported.filter((i) => i.unknown).forEach((i) => toast.warning(`${i.name} : ${i.unknown} joueur(s) introuvable(s) dans les données`));
      if (r.skipped.length) toast.info(`Non importés : ${r.skipped.map((s) => `${s.name} (${s.why})`).join(', ')}`);
      setToken('');
      onDone();
    } catch (e) {
      toast.error((e as Error).message);
    } finally {
      setBusy(false);
      refresh();
    }
  };

  const forget = async () => {
    await api.forgetMpgToken();
    setExp(null);
    toast.success('Jeton MPG effacé');
  };
  const days = exp ? Math.ceil((exp * 1000 - Date.now()) / 86400000) : 0;

  // retour du favori : le jeton arrive dans l'ancre, on l'efface tout de suite de l'URL
  useEffect(() => {
    const m = location.hash.match(/^#mpg=([\w.-]+)$/);
    if (!m) return;
    history.replaceState(null, '', `${location.pathname}#equipes`);
    sync(m[1]);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <Section title="Synchro MPG" footer="Sur l'ordinateur, glissez le bouton dans vos favoris, puis cliquez-le sur mpg.football une fois connecté : vos équipes de tournoi et de ligue arrivent ici, avec le stock d'atouts déjà saisi conservé. Le jeton MPG est gardé sur votre compte jusqu'à son expiration (30 jours) : d'ici là, « Synchroniser » suffit, depuis le téléphone.">
      {exp ? (
        <Row>
          <span className="flex-1 text-sm">Jeton MPG gardé encore {days} jour{days > 1 ? 's' : ''}</span>
          <Button size="sm" variant="ghost" onClick={forget}>Effacer</Button>
          <Button size="sm" disabled={busy} onClick={() => sync()}><RefreshCw className={busy ? 'animate-spin' : ''} /> Synchroniser</Button>
        </Row>
      ) : null}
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
