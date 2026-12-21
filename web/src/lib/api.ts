export type Line = 'G' | 'D' | 'M' | 'A';
export type League = 'L1' | 'PL' | 'LIGA' | 'L2' | 'SA' | 'LDC' | 'LS';

/** Les 7 championnats MPG, dans l'ordre de l'API (/api/leagues). */
export const LEAGUE_NAMES: Record<League, string> = {
  L1: 'Ligue 1',
  PL: 'Premier League',
  LIGA: 'Liga',
  L2: 'Ligue 2',
  SA: 'Serie A',
  LDC: 'Ligue des Champions',
  LS: 'Ligue Super',
};

export interface Player {
  id: string;
  name: string;
  club: string;
  clubLogo?: string;
  clubJersey?: string;
  position: string;
  line: Line;
  cote: number;
  avgNote: number;
  nbNotes: number;
  prevAvgNote: number | null;
  tituRate: number;
  goals: number;
  lastNotes: string[];
  injury: string | null;
  newsFlag: string | null;
  available: boolean;
  playProb: number;
  nextIndex: number;
  seasonValue: number;
  cost?: number;
}

export interface Rules {
  min: Record<Line, number>;
  max: Record<Line, number>;
  sizeMin: number;
  sizeMax: number;
}

export const DEFAULT_RULES: Rules = {
  min: { G: 2, D: 6, M: 6, A: 4 },
  max: { G: 3, D: 9, M: 9, A: 6 },
  sizeMin: 18,
  sizeMax: 24,
};

/** Tournoi (REGLES §10) : 18 joueurs maximum. */
export const TOURNAMENT_RULES: Rules = { ...DEFAULT_RULES, sizeMax: 18 };

async function call<T>(path: string, body?: unknown, init: RequestInit = {}, retried = false): Promise<T> {
  let key = '';
  try {
    key = JSON.parse(localStorage.getItem('mpg-admin-key') ?? '""');
  } catch {
    /* pas de clé */
  }
  const res = await fetch(`/api/${path}`, {
    method: body === undefined ? 'GET' : 'POST',
    headers: body instanceof FormData ? { 'x-admin-key': key } : { 'Content-Type': 'application/json', 'x-admin-key': key },
    body: body instanceof FormData ? body : body === undefined ? undefined : JSON.stringify(body),
    ...init,
  });
  if (res.status === 401 && !retried && !path.startsWith('auth/') && !path.startsWith('squads') && !path.startsWith('drafts') && !path.startsWith('mpg/') && !path.startsWith('push')) {
    // écriture protégée : on demande la clé admin une fois, puis on réessaie
    const k = window.prompt('Clé admin (ADMIN_KEY du serveur)')?.trim();
    if (k) {
      localStorage.setItem('mpg-admin-key', JSON.stringify(k));
      return call<T>(path, body, init, true);
    }
  }
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error((data as any).message ?? `Erreur ${res.status}`);
  return data as T;
}

export const api = {
  players: (l: League) => call<Player[]>(`${l}/players`),
  tournament: (l: League, b: object) =>
    call<{ feasible: boolean; players: Player[]; totalCost: number; totalValue: number; leftover: number; byLine: Record<Line, number> }>(`${l}/tournament`, b),
  auction: (l: League, b: object) => call<AuctionPlan>(`${l}/auction/plan`, b),
  sales: (l: League, b: object) => call<{ saved: number }>(`${l}/auction/sales`, b),
  lineup: (l: League, b: object) => call<LineupRes>(`${l}/lineup`, b),
  standings: (l: League) => call<any[]>(`${l}/standings`),
  nextRound: (l: League) => call<{ matchday: number | null; matches: any[] }>(`${l}/next-round`),
  news: (l: League, q = '') => call<any[]>(`${l}/news${q}`),
  importFile: (l: League, f: File, dry: boolean) => {
    const fd = new FormData();
    fd.append('file', f);
    return call<any>(`${l}/import${dry ? '?dryRun=true' : ''}`, fd);
  },
  squads: () => call<Squad[]>('squads'),
  saveSquad: (s: Squad) => call<Squad>(`squads/${s.id}`, { league: s.league, name: s.name, ids: s.ids, bonuses: s.bonuses ?? {}, tournament: !!s.tournament }, { method: 'PUT' }),
  pushKey: () => call<{ key: string }>('push'),
  pushOn: (s: { endpoint: string; p256dh: string; auth: string }) => call<{ ok: boolean }>('push', s),
  pushOff: (endpoint: string) => call<{ ok: boolean }>('push', { endpoint }, { method: 'DELETE' }),
  me: () => call<{ email: string; mpgTokenExp: number | null; mpgRefresh: boolean }>('auth/me'),
  forgetMpgToken: () => call<{ ok: boolean }>('mpg/token', undefined, { method: 'DELETE' }),
  login: (email: string, password: string) => call<{ email: string }>('auth/login', { email, password }),
  mpgSync: (token?: string) =>
    call<{ imported: { id: string; league: League; name: string; players: number; unknown: number }[]; skipped: { name: string; type: string; why: string }[]; drafts: { id: string; name: string; round: number; owned: number; taken: number }[] }>('mpg/sync', { token: token ?? '' }),
  drafts: () => call<Draft[]>('drafts'),
  saveDraft: (d: Draft) => call<Draft>(`drafts/${d.id}`, d, { method: 'PUT' }),
  deleteDraft: (id: string) => call<{ ok: boolean }>(`drafts/${id}`, undefined, { method: 'DELETE' }),
  mpgMatch: (squad: string) => call<MpgMatch>(`mpg/match?squad=${encodeURIComponent(squad)}`),
  logout: () => call<{ ok: boolean }>('auth/logout', {}),
  changePassword: (current: string, next: string) => call<{ ok: boolean }>('auth/password', { current, new: next }),
  deleteSquad: (id: string) => call<{ ok: boolean }>(`squads/${id}`, undefined, { method: 'DELETE' }),
  refresh: (l: League) => call<any>(`${l}/refresh`, {}),
};

/** Effectif nommé, stocké en base. */
export interface Squad {
  id: string;
  league: League;
  name: string;
  jersey?: string;
  /** équipe de tournoi (REGLES §10) */
  tournament?: boolean;
  ids: string[];
  /** stock d'atouts par nom (REGLES §7) ; absent tant qu'il n'est pas saisi */
  bonuses?: Record<string, number>;
}

/** Draft (mercato aux enchères) suivie, saisie à la main ou synchronisée depuis MPG. */
export interface Draft {
  id: string;
  league: League;
  name: string;
  managers: number;
  budget: number;
  style: 'prudent' | 'equilibre' | 'agressif';
  rules: Rules | null;
  round: number;
  owned: { id: string; price?: number }[];
  taken: { id: string; price?: number; by?: string }[];
  /** prochain tour de mercato MPG (ISO 8601) */
  nextTurn?: string;
  mpg?: boolean;
  syncedAt?: string;
}

/** Un camp de mon match de tournoi MPG en cours (ids de nos joueurs). */
export interface MpgSide { name: string; formation: string; score: number; xi: string[]; bench: string[]; captain: string | null; unknown: number }
export interface MpgMatch { mine: MpgSide; opponent: MpgSide }

export interface AuctionPlan {
  feasible: boolean;
  bids: { player: Player; bid: number; marketPrice: number; priority: number; winProb?: number }[];
  backups: Record<Line, { player: Player; bid: number }[]>;
  needs: Record<Line, number>;
  budgetLeft: number;
  reserve: number;
}

export interface LineupRes {
  formation: string;
  xi: Record<Line, Player[]>;
  bench: Player[];
  captain: string | null;
  total: number;
  missing: number;
  subs: { playerIn: string; playerOut: string; below: number }[];
  bonuses: { name: string; gain: number; target: string | null }[];
}

