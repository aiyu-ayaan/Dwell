import type { Path } from './api.ts';

/** Exact sets that add up: web then desktop, and desktop then web, are the same set. `order` sorts what is inside. */
export function sets(paths: Path[], order: string[]): Path[] {
  const sums = new Map<string, Path>();
  for (const p of paths) { const path = order.filter(k => p.path.includes(k)), key = path.join(' '), old = sums.get(key); if (old) old.people += p.people; else sums.set(key, { path, people: p.people }); }
  return [...sums.values()].sort((a, b) => b.people - a.people);
}
/** What somebody used next. Someone who uses three is in two of these. */
export function moves(paths: Path[]): Path[] {
  const sums = new Map<string, Path>();
  for (const p of paths) p.path.slice(1).forEach((to, i) => { const key = `${p.path[i]} ${to}`, old = sums.get(key); if (old) old.people += p.people; else sums.set(key, { path: [p.path[i], to], people: p.people }); });
  return [...sums.values()].sort((a, b) => b.people - a.people);
}
