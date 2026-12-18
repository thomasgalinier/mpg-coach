import { useEffect, useMemo, useState } from 'react';
import { Database, Gavel, LayoutDashboard, LogOut, Newspaper, Shirt, Trophy, Users } from 'lucide-react';
import { api, LEAGUE_NAMES, type League } from '@/lib/api';
import { useLoad, useSquads, useStored } from '@/lib/hooks';
import { SquadPicker } from '@/components/squads';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Players } from '@/pages/Players';
import { Teams } from '@/pages/Teams';
import { Tournament } from '@/pages/Tournament';
import { Auction } from '@/pages/Auction';
import { Lineup } from '@/pages/Lineup';
import { League as LeaguePage } from '@/pages/League';
import { Data } from '@/pages/Data';
import { Login } from '@/pages/Login';
import { MpgSync } from '@/components/mpgsync';
import { cn } from '@/lib/utils';

const TABS = [
  { k: 'equipes', title: 'Équipes', icon: LayoutDashboard },
  { k: 'compo', title: 'Compo', icon: Shirt },
  { k: 'joueurs', title: 'Joueurs', icon: Users },
  { k: 'tournoi', title: 'Tournoi', icon: Trophy },
  { k: 'encheres', title: 'Enchères', icon: Gavel },
  { k: 'championnat', title: 'Ligue', icon: Newspaper },
  { k: 'donnees', title: 'Données', icon: Database },
] as const;
type Tab = (typeof TABS)[number]['k'];
const fromHash = (): Tab => TABS.find((t) => `#${t.k}` === location.hash)?.k ?? 'equipes';

/** Connexion d'abord : valide le lien magique (?login=…) s'il y en a un, puis demande le compte. */
export function App() {
  const [user, setUser] = useState<string | null | undefined>(undefined);
  const [error, setError] = useState<string>();
  useEffect(() => {
    const token = new URLSearchParams(location.search).get('login');
    if (token) history.replaceState(null, '', location.pathname + location.hash);
    (token ? api.verifyLogin(token) : api.me())
      .then((u) => setUser(u.email))
      .catch((e) => { if (token) setError(e.message); setUser(null); });
  }, []);
  if (user === undefined) return null;
  if (user === null) return <Login error={error} />;
  const logout = () => api.logout().finally(() => setUser(null));
  return <Coach user={user} logout={logout} />;
}

function Coach({ user, logout }: { user: string; logout: () => void }) {
  const [league, setLeague] = useStored<League>('league', 'L1');
  const [tab, setTab] = useState<Tab>(fromHash);
  const sq = useSquads(league);
  const { squad, setSquad } = sq;
  const players = useLoad(() => api.players(league), [league]);
  const round = useLoad(() => api.nextRound(league), [league]);

  useEffect(() => {
    const onHash = () => { setTab(fromHash()); window.scrollTo(0, 0); };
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
  const current = TABS.find((t) => t.k === tab)!;
  // ouvre une équipe du tableau de bord : bascule de championnat si besoin, puis affiche sa compo
  const openTeam = (l: League, id: string) => {
    if (l === league) sq.select(id);
    else {
      try { localStorage.setItem(`squad-current-${l}`, JSON.stringify(id)); } catch { /* ignore */ }
      setLeague(l);
    }
    location.hash = '#compo';
  };
  const toggle = (id: string) => setSquad(squad.includes(id) ? squad.filter((x) => x !== id) : [...squad, id]);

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
            <button aria-label={`Se déconnecter (${user})`} title={user} className="grid size-11 place-items-center text-muted-foreground" onClick={logout}><LogOut className="size-5" /></button>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-6xl px-4 lg:px-8">
          <h1 className="large-title mb-4 mt-4">{current.title}</h1>
          {['compo', 'joueurs', 'tournoi', 'encheres'].includes(tab) && <SquadPicker sq={sq} />}
          {players.error && <p className="mb-4 rounded-xl bg-destructive/10 p-4 text-destructive">API injoignable : {players.error}</p>}
          {tab === 'equipes' && <Teams squads={sq.all} ready={sq.ready} open={openTeam} />}
          {tab === 'equipes' && <div className="mt-6 max-w-xl"><MpgSync onDone={sq.reload} /></div>}
          {tab === 'compo' && <Lineup league={league} players={list} squad={squad} setSquad={setSquad} fixtures={fixtures} stock={sq.current?.bonuses} setStock={sq.setBonuses} />}
          {tab === 'joueurs' && <Players players={list} squad={squad} toggle={toggle} />}
          {tab === 'tournoi' && <Tournament league={league} players={list} saveAs={(n, ids) => sq.create(n, ids)} />}
          {tab === 'encheres' && <Auction league={league} players={list} setSquad={setSquad} />}
          {tab === 'championnat' && <LeaguePage league={league} />}
          {tab === 'donnees' && <Data league={league} onChange={() => { players.reload(); round.reload(); }} />}
        </main>
      </div>

      {/* barre d'onglets (iPhone) */}
      <nav className="material pb-safe fixed inset-x-0 bottom-0 z-30 grid grid-cols-7 border-t lg:hidden" aria-label="Sections">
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
