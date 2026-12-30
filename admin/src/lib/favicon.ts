// The picture in the browser's tab: the chosen app's icon, or a letter like its mark.
export function letterIcon(name: string, background: string, ink: string): string {
  const letter = ([...name.trim()][0] ?? '?').toUpperCase().replace(/[<>&]/g, c => `&#${c.charCodeAt(0)};`);
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="${background}"/><text x="16" y="22.5" font-family="system-ui,sans-serif" font-size="19" font-weight="700" text-anchor="middle" fill="${ink}">${letter}</text></svg>`)}`;
}

/** Dwell's logo, as in docs/logo.svg, for "All apps" and the pages before sign-in. */
export const DWELL_ICON = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect x="2" y="2" width="124" height="124" rx="28" fill="#1d1e22" stroke="#3a3d46" stroke-width="2.5"/><rect x="24" y="34" width="80" height="14" rx="7" fill="#338ced"/><rect x="24" y="57" width="50" height="14" rx="7" fill="#e76624"/><rect x="24" y="80" width="66" height="14" rx="7" fill="#00a888"/></svg>')}`;
