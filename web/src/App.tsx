import { useEffect, useMemo, useState } from 'react';
import { Database, Gavel, LayoutGrid, Newspaper, Trophy, Users } from 'lucide-react';
import { api, type League } from '@/lib/api';
import { useLoad, useStored } from '@/lib/hooks';
import { Segmented } from '@/components/ui/segmented';
import { Players } from '@/pages/Players';
import { Tournament } from '@/pages/Tournament';
import { Auction } from '@/pages/Auction';
import { Lineup } from '@/pages/Lineup';
import { League as LeaguePage } from '@/pages/League';
import { Data } from '@/pages/Data';
import { cn } from '@/lib/utils';

const TABS = [
  { k: 'compo', title: 'Compo', icon: LayoutGrid },
  { k: 'joueurs', title: 'Joueurs', icon: Users },
  { k: 'tournoi', title: 'Tournoi', icon: Trophy },
  { k: 'encheres', title: 'Enchères', icon: Gavel },
  { k: 'championnat', title: 'Championnat', icon: Newspaper },
  { k: 'donnees', title: 'Données', icon: Database },
] as const;
type Tab = (typeof TABS)[number]['k'];
const LEAGUES = [['L1', 'Ligue 1'], ['PL', 'Premier League'], ['LIGA', 'Liga']] as const;
const fromHash = (): Tab => TABS.find((t) => `#${t.k}` === location.hash)?.k ?? 'compo';

export function App() {
  const [league, setLeague] = useStored<League>('league', 'L1');
  const [tab, setTab] = useState<Tab>(fromHash);
  const [squad, setSquad] = useStored<string[]>(`squad-${league}`, []);
  const [scrolled, setScrolled] = useState(false);
  const players = useLoad(() => api.players(league), [league]);
  const round = useLoad(() => api.nextRound(league), [league]);

  useEffect(() => {
    const onHash = () => { setTab(fromHash()); window.scrollTo(0, 0); };
    const onScroll = () => setScrolled(window.scrollY > 40);
    addEventListener('hashchange', onHash);
    addEventListener('scroll', onScroll, { passive: true });
    return () => { removeEventListener('hashchange', onHash); removeEventListener('scroll', onScroll); };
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
  const toggle = (id: string) => setSquad(squad.includes(id) ? squad.filter((x) => x !== id) : [...squad, id]);

  return (
    <div className="min-h-dvh lg:grid lg:grid-cols-[260px_minmax(0,1fr)]">
      {/* barre latérale (iPad / Mac) */}
      <aside className="sticky top-0 hidden h-dvh flex-col gap-1 border-r bg-card/60 p-3 lg:flex">
        <div className="px-3 pb-4 pt-3">
          <div className="text-[22px] font-bold tracking-tight">MPG coach</div>
          <div className="text-[13px] text-muted-foreground">{list.length} joueurs · {round.data?.matchday ? `J${round.data.matchday}` : 'calendrier à charger'}</div>
        </div>
        {TABS.map(({ k, title, icon: Icon }) => (
          <a key={k} href={`#${k}`} aria-current={tab === k ? 'page' : undefined}
            className={cn('flex min-h-11 items-center gap-3 rounded-[10px] px-3 text-[17px]', tab === k ? 'bg-primary text-primary-foreground' : 'hover:bg-input')}>
            <Icon className={cn('size-5', tab === k ? '' : 'text-primary')} />{title}
          </a>
        ))}
      </aside>

      <div className="pb-24 lg:pb-10">
        {/* barre de navigation translucide */}
        <header className={cn('material sticky top-0 z-30 border-b transition-colors', scrolled ? 'border-border' : 'border-transparent bg-transparent backdrop-blur-none')}>
          <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-3 px-4 lg:px-8">
            <span className={cn('text-[17px] font-semibold transition-opacity', scrolled ? 'opacity-100' : 'opacity-0')}>{current.title}</span>
            <Segmented label="Championnat" value={league} onChange={setLeague} options={LEAGUES} />
          </div>
        </header>

        <main className="mx-auto max-w-6xl px-4 lg:px-8">
          <h1 className="large-title mb-4 mt-1">{current.title}</h1>
          {players.error && <p className="mb-4 rounded-xl bg-destructive/10 p-4 text-destructive">API injoignable : {players.error}</p>}
          {tab === 'compo' && <Lineup league={league} players={list} squad={squad} setSquad={setSquad} fixtures={fixtures} />}
          {tab === 'joueurs' && <Players players={list} squad={squad} toggle={toggle} />}
          {tab === 'tournoi' && <Tournament league={league} players={list} setSquad={setSquad} />}
          {tab === 'encheres' && <Auction league={league} players={list} setSquad={setSquad} />}
          {tab === 'championnat' && <LeaguePage league={league} />}
          {tab === 'donnees' && <Data league={league} onChange={() => { players.reload(); round.reload(); }} />}
        </main>
      </div>

      {/* barre d'onglets (iPhone) */}
      <nav className="material pb-safe fixed inset-x-0 bottom-0 z-30 grid grid-cols-6 border-t lg:hidden" aria-label="Sections">
        {TABS.map(({ k, title, icon: Icon }) => (
          <a key={k} href={`#${k}`} aria-current={tab === k ? 'page' : undefined}
            className={cn('flex min-h-[50px] flex-col items-center justify-center gap-0.5 text-[10px] font-medium', tab === k ? 'text-primary' : 'text-muted-foreground')}>
            <Icon className="size-6" strokeWidth={tab === k ? 2.4 : 1.8} />{title}
          </a>
        ))}
      </nav>
    </div>
  );
}
