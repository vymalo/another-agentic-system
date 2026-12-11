const number = new Intl.NumberFormat("en-US");
export const n = (v: number) => number.format(v);
export const plural = (count: number, one: string, many = `${one}s`) =>
  `${n(count)} ${count === 1 ? one : many}`;

/** Milliseconds as the two largest units that matter: `1 h 12 min`, `3 min 20 s`, `45 s`, `850 ms`. */
export function duration(ms: number): string {
  if (ms < 1000) return `${n(ms)} ms`;
  const s = Math.round(ms / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h > 0) return `${n(h)} h ${m} min`;
  if (m > 0) return `${m} min ${s % 60} s`;
  return `${s} s`;
}
