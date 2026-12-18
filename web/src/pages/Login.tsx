import { useState } from 'react';
import { Mail } from 'lucide-react';
import { api } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** Connexion par lien magique : on saisit son e-mail, on clique le lien reçu. */
export function Login({ error }: { error?: string }) {
  const [email, setEmail] = useState('');
  const [state, setState] = useState<'idle' | 'busy' | 'sent'>('idle');
  const [msg, setMsg] = useState(error ?? '');
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    setState('busy');
    setMsg('');
    try {
      await api.requestLogin(email);
      setState('sent');
    } catch (err) {
      setMsg((err as Error).message);
      setState('idle');
    }
  };
  return (
    <main className="mx-auto grid min-h-dvh max-w-sm content-center gap-4 px-6">
      <h1 className="large-title">MPG coach</h1>
      {state === 'sent' ? (
        <p className="text-[15px]">Lien envoyé à <b>{email}</b>. Ouvrez-le sur cet appareil, il est valable 15 minutes.</p>
      ) : (
        <form onSubmit={send} className="grid gap-3">
          <label htmlFor="email" className="text-[15px] text-muted-foreground">Recevez un lien de connexion par e-mail, sans mot de passe.</label>
          <Input id="email" type="email" required autoComplete="email" inputMode="email" placeholder="vous@exemple.fr" value={email} onChange={(e) => setEmail(e.target.value)} className="h-11" />
          <Button type="submit" disabled={state === 'busy'}><Mail /> Recevoir le lien</Button>
        </form>
      )}
      {msg && <p className="text-[15px] text-destructive">{msg}</p>}
    </main>
  );
}
