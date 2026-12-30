// The picture in the browser's tab: the chosen app's icon, or a letter like its mark.
export function letterIcon(name: string, background: string, ink: string): string {
  const letter = ([...name.trim()][0] ?? '?').toUpperCase().replace(/[<>&]/g, c => `&#${c.charCodeAt(0)};`);
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="${background}"/><text x="16" y="22.5" font-family="system-ui,sans-serif" font-size="19" font-weight="700" text-anchor="middle" fill="${ink}">${letter}</text></svg>`)}`;
}

/** Dwell's own, for "All apps" and the pages before sign-in. */
export const DWELL_ICON = letterIcon('Dwell', '#15161a', '#f4f4f2');
