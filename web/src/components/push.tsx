import { useEffect, useState } from 'react';
import { Bell, BellOff } from 'lucide-react';
import { toast } from 'sonner';
import { api } from '@/lib/api';
import { Button } from '@/components/ui/button';

const b64 = (b: ArrayBuffer | null) => btoa(String.fromCharCode(...new Uint8Array(b ?? new ArrayBuffer(0)))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const unb64 = (s: string) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));

/** Alertes push : prévient quand un joueur régulier de tes équipes devient indisponible. */
export function PushToggle() {
  const [sub, setSub] = useState<PushSubscription | null | undefined>(undefined);
  const ok = 'serviceWorker' in navigator && 'PushManager' in window;
  useEffect(() => {
    if (ok) navigator.serviceWorker.register('/sw.js').then((r) => r.pushManager.getSubscription()).then(setSub).catch(() => setSub(null));
  }, [ok]);
  if (!ok) return null;
  const on = async () => {
    try {
      if ((await Notification.requestPermission()) !== 'granted') return toast.error('Notifications refusées dans le navigateur');
      const { key } = await api.pushKey();
      const s = await (await navigator.serviceWorker.ready).pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: unb64(key) });
      await api.pushOn({ endpoint: s.endpoint, p256dh: b64(s.getKey('p256dh')), auth: b64(s.getKey('auth')) });
      setSub(s);
      toast.success('Alertes activées sur cet appareil');
    } catch (e) { toast.error((e as Error).message); }
  };
  const off = async () => {
    if (!sub) return;
    await api.pushOff(sub.endpoint).catch(() => {});
    await sub.unsubscribe();
    setSub(null);
  };
  return (
    <section className="grid gap-2">
      <h2 className="text-[17px] font-semibold">Alertes</h2>
      <p className="text-[15px] text-muted-foreground">Une notification quand un joueur régulier de tes équipes devient blessé ou suspendu.</p>
      {sub === undefined ? null : sub
        ? <Button variant="secondary" onClick={off}><BellOff /> Désactiver sur cet appareil</Button>
        : <Button onClick={on}><Bell /> Activer les alertes</Button>}
    </section>
  );
}
