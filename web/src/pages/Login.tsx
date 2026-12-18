import { useState } from 'react';
import { LogIn } from 'lucide-react';
import { api } from '@/lib/api';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** Connexion par e-mail et mot de passe. La première connexion d'une adresse invitée crée le compte. */
export function Login({ onLogin }: { onLogin: (email: string) => void }) {
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setMsg('');
    try {
      onLogin((await api.login(email, password)).email);
    } catch (err) {
      setMsg((err as Error).message);
      setBusy(false);
    }
  };
  return (
    <main className="mx-auto grid min-h-dvh max-w-sm content-center gap-4 px-6">
      <h1 className="large-title">MPG coach</h1>
      <form onSubmit={send} className="grid gap-3">
        <Input type="email" required autoComplete="username" inputMode="email" aria-label="E-mail" placeholder="vous@exemple.fr" value={email} onChange={(e) => setEmail(e.target.value)} className="h-11" />
        <Input type="password" required minLength={8} autoComplete="current-password" aria-label="Mot de passe" placeholder="Mot de passe (8 caractères minimum)" value={password} onChange={(e) => setPassword(e.target.value)} className="h-11" />
        <Button type="submit" disabled={busy}><LogIn /> Se connecter</Button>
        <p className="text-[13px] text-muted-foreground">Première connexion : le mot de passe saisi devient celui du compte.</p>
      </form>
      {msg && <p className="text-[15px] text-destructive">{msg}</p>}
    </main>
  );
}
