export type Role = 'viewer' | 'editor' | 'owner';
export type Platform = 'web' | 'desktop' | 'android';
export type Provider = { id: number; kind: string; name: string };
export type App = { id: number; name: string; platforms: Platform[]; role: Role; open_feedback: number };
/** `role` counts for all apps, also later ones. `apps` holds roles for single apps. */
export type Access = { role: Role | null; apps: Record<string, Role> };
export type Member = Access & { id: number; name: string; email: string; must_change_password: boolean };
export type Me = { member: Member; has_password: boolean; providers: number[] };
export type Rule = { platforms: Platform[]; from: string | null; below: string | null; countries: string[]; percent: number; value: unknown };
export type Setting = { name: string; value: unknown; rules: Rule[]; off: boolean };
export type Kind = 'switch' | 'number' | 'text' | 'json';
export type Control = Setting & { app: number; key: string; kind: Kind; version: number };
export type Feedback = { app: number; id: string; kind: 'problem' | 'idea' | 'rating' | 'other'; score: number | null; message: string; platform: Platform; version: string; country: string; at: string };
export type Report = {
  people: number; before: number; fresh: number; visits: number; now: number;
  days: { day: string; people: number; visits: number }[]; platforms: { platform: Platform; people: number }[];
  actions: { name: string; people: number; times: number }[]; versions: { platform: Platform; version: string; people: number }[];
  countries: { country: string; people: number }[]; small_countries: number; unknown_countries: number;
};

/** Its message is written for the person and can be shown as it is. */
export class Failed extends Error {
  status: number;
  constructor(status: number, message: string) { super(message); this.status = status; }
}

/** Sends a request to the admin service. Answers without content give undefined. */
export async function api<T = void>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, { method, ...(body === undefined ? {} : { headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }) });
  } catch {
    throw new Failed(0, 'Dwell cannot be reached. Check your connection and try again.');
  }
  const text = await response.text();
  if (response.ok) return (text ? JSON.parse(text) : undefined) as T;
  throw new Failed(response.status, reason(response.status, text));
}

/** nginx answers with its own page instead of JSON when it is too busy or a service is down. */
export function reason(status: number, text: string): string {
  try {
    const { error } = JSON.parse(text) as { error?: unknown };
    if (typeof error === 'string') return `${error}.`;
  } catch { /* not from the admin service */ }
  if (status === 429) return 'Too many attempts. Wait a minute and try again.';
  if (status >= 500) return 'Dwell is not ready. Try again in a moment.';
  return 'That did not work. Reload the page and try again.';
}

export const message = (e: unknown) => e instanceof Error ? e.message : String(e);

/** What the way back from a login service reports in the address. */
export function returnError(search: string): string {
  const code = new URLSearchParams(search).get('error');
  if (!code) return '';
  return ({
    'not-connected': 'This account is not connected to anyone in the team. Open your invite link, or sign in with your password.',
    'already-connected': 'This account already belongs to someone else in the team.',
    'try-again': 'The sign-in took too long. Try again.',
  } as Record<string, string>)[code] ?? 'The login service did not confirm who you are. Try again.';
}
