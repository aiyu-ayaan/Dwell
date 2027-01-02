import type { Rating } from './api.ts';

/** Totals of some of the rows. `average` is null while nobody has rated. `scores` counts 5 first, then down to 1. */
export function rate(rows: Rating[], which: 'count' | 'recent' = 'count') {
  const scores = [5, 4, 3, 2, 1].map(score => rows.reduce((n, r) => r.score === score ? n + r[which] : n, 0));
  const count = scores.reduce((a, b) => a + b, 0);
  return { scores, count, average: count ? scores.reduce((sum, n, i) => sum + n * (5 - i), 0) / count : null };
}
/** Always with one digit, so 4 and 4.1 read as the same kind of number. */
export const stars = (average: number) => average.toFixed(1);
