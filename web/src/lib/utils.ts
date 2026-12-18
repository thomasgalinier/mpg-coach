import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';
import type { Line } from './api';

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export const fmt = (x: number, d = 2) => x.toFixed(d).replace('.', ',');

export const LINE_NAMES: Record<Line, string> = { G: 'Gardiens', D: 'Défenseurs', M: 'Milieux', A: 'Attaquants' };
/** Regroupe par poste (G, D, M, A), chaque groupe trié par `key` décroissant ; postes vides omis. */
export function byLine<T>(items: T[], line: (t: T) => Line, key: (t: T) => number): [Line, T[]][] {
  return (['G', 'D', 'M', 'A'] as Line[])
    .map((l) => [l, items.filter((t) => line(t) === l).sort((a, b) => key(b) - key(a))] as [Line, T[]])
    .filter(([, v]) => v.length);
}
