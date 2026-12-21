type Cell = string | number | null;
/** Names come from apps, and their keys are public. A sheet must not run one that looks like a formula. */
const cell = (v: Cell) => { const s = typeof v === 'string' && /^[=+\-@\t\r]/.test(v) ? `'${v}` : String(v ?? ''); return /[",\n\r]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s; };
export const csv = (rows: Cell[][]) => rows.map(r => r.map(cell).join(',')).join('\r\n');

export function download(name: string, text: string, type = 'text/csv') {
  // The mark at the start tells Excel that this is UTF-8.
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([type === 'text/csv' ? '\ufeff' : '', text], { type })), download: name });
  a.click(); URL.revokeObjectURL(a.href);
}
