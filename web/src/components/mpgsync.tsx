import { useEffect, useState } from 'react';
import { Copy, RefreshCw } from 'lucide-react';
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
  // refresh token gardé : le serveur renouvelle seul le jeton
  const [auto, setAuto] = useState(false);
  const refresh = () => api.me().then((u) => { setExp(u.mpgTokenExp); setAuto(u.mpgRefresh); }).catch(() => {});
  useEffect(() => { refresh(); }, []);
  // lancé sur mpg.football : copie le jeton dans le presse-papier (pour le coller ici si le renvoi échoue), puis revient sur l'appli
  const bookmarklet = `javascript:(()=>{const e=Object.entries(localStorage).filter(([k])=>k.startsWith('@@auth0spajs@@')&&!k.includes('@@user@@')).map(([,v])=>JSON.parse(v).body).find((b)=>b?.access_token);if(!e)return alert('Connectez-vous sur mpg.football puis relancez le favori');const t=[e.access_token,e.refresh_token||'',e.client_id||''].join('~');const go=()=>{location.href='${location.origin}/#mpg='+t};(navigator.clipboard?navigator.clipboard.writeText(t):Promise.reject()).catch(()=>{}).then(go)})()`;
  // navigator.clipboard n'existe pas en http (page non sécurisée) : repli sur un champ caché + execCommand
  const copyText = async (text: string) => {
    try {
      if (navigator.clipboard && window.isSecureContext) { await navigator.clipboard.writeText(text); return true; }
    } catch { /* repli ci-dessous */ }
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.cssText = 'position:fixed;top:0;left:0;opacity:0;font-size:16px';
    document.body.appendChild(ta);
    ta.focus();
    ta.setSelectionRange(0, text.length);
    let ok = false;
    try { ok = document.execCommand('copy'); } catch { /* refusé */ }
    ta.remove();
    return ok;
  };
  // alerte (et non un toast discret) : sur mobile, on doit être sûr que la copie a eu lieu
  const copyScript = async () => {
    if (await copyText(bookmarklet)) alert("Script copié ✅\n\nCrée un favori (n'importe quelle page), puis modifie son adresse : efface tout et colle le script. Donne-lui un nom court, par exemple « mpg ».");
    else prompt('Copie refusée. Sélectionne ce texte, copie-le, puis colle-le comme adresse du favori :', bookmarklet);
  };
  const paste = () => (navigator.clipboard?.readText() ?? Promise.reject()).then((t) => { if (t.trim()) sync(t); else toast.error('Presse-papier vide'); }).catch(() => toast.error('Collage indisponible ici : colle le jeton dans le champ à côté'));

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
    setAuto(false);
    toast.success('Jeton MPG effacé');
  };
  const days = exp ? Math.ceil((exp * 1000 - Date.now()) / 86400000) : 0;

  // retour du favori : le jeton arrive dans l'ancre, on l'efface tout de suite de l'URL
  useEffect(() => {
    const m = location.hash.match(/^#mpg=([\w.~-]+)$/);
    if (!m) return;
    history.replaceState(null, '', `${location.pathname}#accueil`);
    sync(m[1]);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <Section title="Synchro MPG" footer="Le jeton ne se lit que sur mpg.football : lance le favori une fois connecté. Il copie le jeton dans le presse-papier et revient ici ; si le retour échoue, touche « Coller ». Sur iPhone : crée un favori quelconque, puis modifie son adresse en collant « Copier le script ». La connexion est gardée sur ton compte et renouvelée automatiquement : après ce premier passage, « Synchroniser » suffit, depuis le téléphone.">
      {exp || auto ? (
        <Row>
          <span className={`flex-1 text-sm ${!auto && days <= 5 ? 'font-medium text-warning' : ''}`}>
            {auto ? 'Connexion MPG gardée, renouvelée automatiquement' : `Jeton MPG gardé encore ${days} jour${days > 1 ? 's' : ''}${days <= 5 ? ' : renouvelle-le' : ''}`}
          </span>
          <Button size="sm" variant="ghost" onClick={forget}>Effacer</Button>
          <Button size="sm" disabled={busy} onClick={() => sync()}><RefreshCw className={busy ? 'animate-spin' : ''} /> Synchroniser</Button>
        </Row>
      ) : null}
      <Row>
        <a ref={(a) => a?.setAttribute('href', bookmarklet)} onClick={(e) => { e.preventDefault(); toast.info('Glissez ce bouton dans la barre de favoris'); }}
          className="text-link font-medium">⭐ Envoyer à MPG coach</a>
      </Row>
      <Row>
        <Button variant="secondary" className="w-full" onClick={copyScript}><Copy /> Copier le script (favori sur mobile)</Button>
      </Row>
      <Row>
        <Button size="sm" variant="secondary" disabled={busy} onClick={paste}>Coller</Button>
        <Input aria-label="Jeton MPG" placeholder="ou collez le jeton MPG" value={token} onChange={(e) => setToken(e.target.value)} className="bg-transparent px-0" />
        <Button size="sm" disabled={!token.trim() || busy} onClick={() => sync(token)}><RefreshCw className={busy ? 'animate-spin' : ''} /> Importer</Button>
      </Row>
    </Section>
  );
}
