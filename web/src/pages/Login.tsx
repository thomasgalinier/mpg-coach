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

/** Changement de mot de passe ; les autres appareils sont déconnectés. */
export function PasswordForm({ user }: { user: string }) {
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const send = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setMsg(null);
    try {
      await api.changePassword(current, next);
      setCurrent('');
      setNext('');
      setMsg({ ok: true, text: 'Mot de passe changé. Les autres appareils sont déconnectés.' });
    } catch (err) {
      setMsg({ ok: false, text: (err as Error).message });
    }
    setBusy(false);
  };
  return (
    <section className="grid gap-3">
      <h2 className="text-[17px] font-semibold">Mon compte</h2>
      <p className="text-[15px] text-muted-foreground">{user}</p>
      <form onSubmit={send} className="grid gap-3">
        <input type="email" autoComplete="username" value={user} readOnly hidden />
        <Input type="password" required autoComplete="current-password" aria-label="Mot de passe actuel" placeholder="Mot de passe actuel" value={current} onChange={(e) => setCurrent(e.target.value)} className="h-11" />
        <Input type="password" required minLength={8} autoComplete="new-password" aria-label="Nouveau mot de passe" placeholder="Nouveau mot de passe (8 caractères minimum)" value={next} onChange={(e) => setNext(e.target.value)} className="h-11" />
        <Button type="submit" variant="secondary" disabled={busy}>Changer de mot de passe</Button>
      </form>
      {msg && <p className={msg.ok ? 'text-[15px] text-muted-foreground' : 'text-[15px] text-destructive'}>{msg.text}</p>}
    </section>
  );
}
