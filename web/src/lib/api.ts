export type Line = 'G' | 'D' | 'M' | 'A';
export type League = 'L1' | 'PL' | 'LIGA';

export interface Player {
  id: string;
  name: string;
  club: string;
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

async function call<T>(path: string, body?: unknown, init: RequestInit = {}): Promise<T> {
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
  unmapped: (l: League) => call<{ clubsWithoutTeam: string[]; teamsWithoutPlayers: { name: string; tla: string; mpgCode: string }[] }>(`${l}/teams/unmapped`),
  importFile: (l: League, f: File, dry: boolean) => {
    const fd = new FormData();
    fd.append('file', f);
    return call<any>(`${l}/import${dry ? '?dryRun=true' : ''}`, fd);
  },
  refresh: (l: League) => call<any>(`${l}/refresh`, {}),
};

export interface AuctionPlan {
  feasible: boolean;
  bids: { player: Player; bid: number; marketPrice: number; priority: number }[];
  backups: Record<Line, { player: Player; bid: number }[]>;
  needs: Record<Line, number>;
  budgetLeft: number;
  reserve: number;
}

export interface LineupRes {
  formation: string;
  xi: Record<Line, Player[]>;
  bench: Player[];
  total: number;
  missing: number;
}

