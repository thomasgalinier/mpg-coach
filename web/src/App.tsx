import { useEffect, useMemo, useState } from 'react';
import { CircleUser, Gavel, LogOut, Moon, Shield, Shirt, Sun, Trophy, Users } from 'lucide-react';
import { toast } from 'sonner';
import { api, LEAGUE_NAMES, type League } from '@/lib/api';
import { useLoad, useSquads, useStored } from '@/lib/hooks';
import { SquadPicker } from '@/components/squads';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Segmented } from '@/components/ui/segmented';
import { Button } from '@/components/ui/button';
import { Players } from '@/pages/Players';
import { Teams } from '@/pages/Teams';
import { Tournament } from '@/pages/Tournament';
import { Auction } from '@/pages/Auction';
import { Lineup } from '@/pages/Lineup';
import { League as LeaguePage } from '@/pages/League';
import { Data } from '@/pages/Data';
import { Login, PasswordForm } from '@/pages/Login';
import { MpgSync } from '@/components/mpgsync';
import { PushToggle } from '@/components/push';
import { cn } from '@/lib/utils';

// 5 onglets (barre iPhone), plus la page Compte ouverte depuis l'en-tête
const TABS = [
  { k: 'accueil', title: 'Accueil', icon: Shield },
  { k: 'compo', title: 'Compo', icon: Shirt },
  { k: 'mercato', title: 'Mercato', icon: Gavel },
  { k: 'joueurs', title: 'Joueurs', icon: Users },
  { k: 'ligue', title: 'Ligue', icon: Trophy },
] as const;
const COMPTE = { k: 'compte', title: 'Compte', icon: CircleUser } as const;
type Tab = (typeof TABS)[number]['k'] | 'compte';
// anciennes ancres gardées : Mercato a deux vues, #encheres (ligue) et #tournoi
const ALIASES: Record<string, Tab> = { equipes: 'accueil', encheres: 'mercato', tournoi: 'mercato', championnat: 'ligue', donnees: 'compte' };
const hashKey = () => location.hash.slice(1);
const fromHash = (): Tab => {
  const h = hashKey();
  return ALIASES[h] ?? [...TABS, COMPTE].find((t) => t.k === h)?.k ?? 'accueil';
};
const MERCATO = [['encheres', 'Enchères (ligue)'], ['tournoi', 'Tournoi']] as const;

/** Clair / sombre : le choix est gardé, sinon on suit le réglage du système (voir index.html). */
function ThemeToggle() {
  const [dark, setDark] = useState(() => document.documentElement.classList.contains('dark'));
  const flip = () => {
    const d = !dark;
    document.documentElement.classList.toggle('dark', d);
    try { localStorage.setItem('theme', d ? 'dark' : 'light'); } catch { /* mode privé */ }
    document.querySelectorAll('meta[name=theme-color]').forEach((m) => m.setAttribute('content', d ? '#0a1128' : '#f4f5f8'));
    setDark(d);
  };
  return (
    <button onClick={flip} aria-label={dark ? 'Passer en mode clair' : 'Passer en mode sombre'} className="grid size-11 place-items-center rounded-md text-muted-foreground hover:text-foreground">
      {dark ? <Sun className="size-5" /> : <Moon className="size-5" />}
    </button>
  );
}

/** Connexion d'abord. */
export function App() {
  const [user, setUser] = useState<string | null | undefined>(undefined);
  useEffect(() => { api.me().then((u) => setUser(u.email)).catch(() => setUser(null)); }, []);
  if (user === undefined) return null;
  if (user === null) return <Login onLogin={setUser} />;
  const logout = () => api.logout().finally(() => setUser(null));
  return <Coach user={user} logout={logout} />;
}

function Coach({ user, logout }: { user: string; logout: () => void }) {
  const [league, setLeague] = useStored<League>('league', 'L1');
  const [tab, setTab] = useState<Tab>(fromHash);
  const [view, setView] = useState(hashKey);
  const sq = useSquads(league);
  const { squad } = sq;
  const [syncing, setSyncing] = useState(false);
  // synchro MPG automatique à l'ouverture, tant que le jeton gardé sur le compte est valide
  useEffect(() => {
    api.me().then((u) => {
      if (location.hash.startsWith('#mpg=') || (!u.mpgRefresh && !u.mpgTokenExp)) return;
      setSyncing(true);
      return api.mpgSync().then(sq.reload).catch((e) => toast.error(`Synchro MPG : ${e.message}`)).finally(() => setSyncing(false));
    }).catch(() => {});
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const players = useLoad(() => api.players(league), [league]);
  const round = useLoad(() => api.nextRound(league), [league]);

  useEffect(() => {
    const onHash = () => { setTab(fromHash()); setView(hashKey()); window.scrollTo(0, 0); };
    addEventListener('hashchange', onHash);
    return () => { removeEventListener('hashchange', onHash); };
  }, []);

  const fixtures = useMemo(() => {
    const m = new Map<string, string>();
    round.data?.matches.forEach((x) => {
      if (x.homeCode) m.set(x.homeCode, `vs ${x.awayCode ?? x.awayName}`);
      if (x.awayCode) m.set(x.awayCode, `@ ${x.homeCode ?? x.homeName}`);
    });
    return m;
  }, [round.data]);

  const list = players.data ?? [];
  const current = [...TABS, COMPTE].find((t) => t.k === tab)!;
  const mercato = view === 'tournoi' ? 'tournoi' : 'encheres';
  // ouvre une équipe du tableau de bord : bascule de championnat si besoin, puis affiche sa compo
  const openTeam = (l: League, id: string) => {
    if (l === league) sq.select(id);
    else {
      try { localStorage.setItem(`squad-current-${l}`, JSON.stringify(id)); } catch { /* ignore */ }
      setLeague(l);
    }
    location.hash = '#compo';
  };

  return (
    <div className="min-h-dvh lg:grid lg:grid-cols-[260px_minmax(0,1fr)]">
      {/* barre latérale (iPad / Mac) */}
      <aside className="sticky top-0 hidden h-dvh flex-col gap-1 border-r bg-card/60 p-3 lg:flex">
        <div className="px-3 pb-4 pt-3">
          <div className="text-xl font-bold tracking-tight">MPG coach</div>
          <div className="text-[13px] text-muted-foreground">{list.length} joueurs · {round.data?.matchday ? `J${round.data.matchday}` : 'calendrier à charger'}</div>
        </div>
        {TABS.map(({ k, title, icon: Icon }) => (
          <a key={k} href={`#${k}`} aria-current={tab === k ? 'page' : undefined}
            className={cn('flex min-h-11 items-center gap-3 rounded-md px-3 text-sm font-medium', tab === k ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:bg-accent hover:text-accent-foreground')}>
            <Icon className="size-4" />{title}
          </a>
        ))}
        <a href="#compte" aria-current={tab === 'compte' ? 'page' : undefined}
          className={cn('mt-auto flex min-h-11 items-center gap-3 rounded-md px-3 text-sm font-medium', tab === 'compte' ? 'bg-primary text-primary-foreground' : 'text-muted-foreground hover:bg-accent hover:text-accent-foreground')}>
          <CircleUser className="size-4" /><span className="truncate">{user}</span>
        </a>
      </aside>

      <div className="pb-24 lg:pb-10">
        {/* barre de navigation translucide */}
        <header className={cn('material sticky top-0 z-30 border-b')}>
          <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-3 px-4 lg:px-8">
            <span className="text-base font-semibold lg:hidden">MPG coach</span><span className="hidden lg:block" />
            <div className="flex items-center gap-2">
            <Select value={league} onValueChange={(v) => setLeague(v as League)}>
              <SelectTrigger aria-label="Championnat" className="min-w-40"><SelectValue /></SelectTrigger>
              <SelectContent>
                {Object.entries(LEAGUE_NAMES).map(([k, n]) => <SelectItem key={k} value={k}>{n}</SelectItem>)}
              </SelectContent>
            </Select>
            <ThemeToggle />
            <a href="#compte" aria-label={`Compte (${user})`} title={user} className={cn('grid size-11 place-items-center lg:hidden', tab === 'compte' ? 'text-primary' : 'text-muted-foreground')}><CircleUser className="size-6" /></a>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-6xl px-4 lg:px-8">
          <h1 className="large-title mb-4 mt-4">{current.title}</h1>
          {tab === 'mercato' && <Segmented label="Mercato" value={mercato} onChange={(v) => { location.hash = `#${v}`; }} options={MERCATO} className="mb-4 w-full sm:w-auto" />}
          {tab === 'compo' && <SquadPicker sq={sq} />}
          {players.error && <p className="mb-4 rounded-xl bg-destructive/10 p-4 text-destructive">API injoignable : {players.error}</p>}
          {tab === 'accueil' && <Teams squads={sq.all} ready={sq.ready} syncing={syncing} open={openTeam} reload={sq.reload} />}
          {tab === 'compo' && <Lineup squadId={sq.current?.id} league={league} players={list} squad={squad} fixtures={fixtures} stock={sq.current?.bonuses} setStock={sq.setBonuses} tournament={!!sq.current?.tournament} setTournament={sq.setTournament} />}
          {tab === 'joueurs' && <Players players={list} squad={squad} />}
          {tab === 'mercato' && mercato === 'tournoi' && <Tournament league={league} players={list} />}
          {tab === 'mercato' && mercato === 'encheres' && <Auction league={league} players={list} />}
          {tab === 'ligue' && <LeaguePage league={league} />}
          {tab === 'compte' && (
            <div className="grid max-w-xl gap-8">
              <MpgSync onDone={sq.reload} />
              <PushToggle />
              <PasswordForm user={user} />
              <Button variant="secondary" onClick={logout}><LogOut /> Se déconnecter</Button>
              <div>
                <h2 className="text-[17px] font-semibold">Données</h2>
                <p className="text-[15px] text-muted-foreground">Réservé à l'administrateur du serveur : import manuel et rafraîchissement des données MPG Stats ({LEAGUE_NAMES[league]}).</p>
                <Data league={league} onChange={() => { players.reload(); round.reload(); }} />
              </div>
            </div>
          )}
        </main>
      </div>

      {/* barre d'onglets (iPhone) */}
      <nav className="material pb-safe fixed inset-x-0 bottom-0 z-30 grid grid-cols-5 border-t lg:hidden" aria-label="Sections">
        {TABS.map(({ k, title, icon: Icon }) => (
          <a key={k} href={`#${k}`} aria-current={tab === k ? 'page' : undefined}
            className={cn('flex min-h-[50px] flex-col items-center justify-center gap-0.5 text-[11px] font-medium', tab === k ? 'text-primary' : 'text-muted-foreground')}>
            <Icon className="size-6" strokeWidth={tab === k ? 2.4 : 1.8} />{title}
          </a>
        ))}
      </nav>
    </div>
  );
}
