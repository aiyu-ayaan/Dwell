// The rules that need no state: what is valid, what an answer means, how long to wait.
export type Kind = 'problem' | 'idea' | 'rating' | 'other';
export type Props = Record<string, unknown>;
export type Values = Record<string, unknown>;

export const MAX_MESSAGE = 5000, MAX_EVENTS = 500, MAX_BATCH = 900_000, MAX_LAST = 60_000, MAX_ANSWER = 1_000_000;
const MAX_NAME = 100, MAX_PROPS = 8 * 1024, MAX_VERSION = 50, MAX_DEPTH = 20, DAY = 86_400, KINDS: unknown[] = ['problem', 'idea', 'rating', 'other'];

const encoder = new TextEncoder();
export const bytes = (text: string) => encoder.encode(text).length;
export const letters = (text: string) => [...text].length;

/** JSON that every server can read. Half of an emoji would make the server refuse the whole batch. */
export const json = (value: unknown) => JSON.stringify(value).replace(/\\(ud[89a-f][0-9a-f]{2}|.)/g, (all, sign: string) => sign.length > 1 ? '\\ufffd' : all);

export const isGroup = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);

export function parse(text: string | null | undefined): unknown {
  try { return JSON.parse(text ?? 'null') as unknown; } catch { return null; }
}

/** Whether groups and lists are at most 20 deep. The intake cannot read a much deeper one and refuses the whole batch with it, for ever. */
function flat(text: string) {
  let depth = 0;
  for (const [sign] of text.replace(/"(?:[^"\\]|\\.)*"/g, '').matchAll(/[[\]{}]/g)) if ((depth += sign === '{' || sign === '[' ? 1 : -1) > MAX_DEPTH) return false;
  return true;
}

/** The server refuses everything with a longer version. */
export const goodVersion = (version: unknown) => [...String(version ?? '').replaceAll('\0', '')].slice(0, MAX_VERSION).join('');

/** The properties as JSON, or null when the server would refuse the event. */
export function goodEvent(name: unknown, props: unknown = {}): string | null {
  if (typeof name !== 'string' || !name.trim() || letters(name) > MAX_NAME || !isGroup(props)) return null;
  try { // a circle or a BigInt has no JSON
    const text = json(props);
    return bytes(text) <= MAX_PROPS && flat(text) && isGroup(parse(text)) ? text : null;
  } catch { return null; }
}

export function goodFeedback(kind: unknown, score: unknown, message: unknown): kind is Kind {
  return KINDS.includes(kind) && typeof message === 'string' && letters(message) <= MAX_MESSAGE && !message.includes('\0')
    && (score == null || Number.isInteger(score) && Number(score) >= 1 && Number(score) <= 5) && (kind === 'rating' ? score != null : !!message.trim());
}

/** A random UUID, or version 7 when a time is given. `crypto.randomUUID` is missing on pages without https. */
export function uuid(time?: number): string {
  const b = crypto.getRandomValues(new Uint8Array(16));
  if (time !== undefined) for (let i = 0; i < 6; i++) b[i] = Math.floor(time / 2 ** (8 * (5 - i))) % 256;
  b[6] = b[6]! & 15 | (time === undefined ? 0x40 : 0x70);
  b[8] = b[8]! & 63 | 0x80;
  const hex = Array.from(b, n => n.toString(16).padStart(2, '0')).join('');
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
}

/** Who the token names. The server checks the signature. */
export function subject(token: unknown): string | null {
  try {
    const part = String(token).split('.')[1]!.replace(/-/g, '+').replace(/_/g, '/');
    const claims = parse(new TextDecoder().decode(Uint8Array.from(atob(part), c => c.charCodeAt(0))));
    return isGroup(claims) && ['string', 'number'].includes(typeof claims.sub) && claims.sub !== '' ? String(claims.sub) : null;
  } catch { return null; }
}

/** The address to send to, or what is wrong with it. */
export function address(url: string): { base: string } | { wrong: string } {
  try {
    const u = new URL(url);
    if (u.protocol !== 'https:' && !(u.protocol === 'http:' && ['localhost', '127.0.0.1', '10.0.2.2'].includes(u.hostname))) return { wrong: 'The address of Dwell must start with https. Nothing is sent.' };
    return { base: u.origin + u.pathname.replace(/\/+$/, '') };
  } catch { return { wrong: 'The address of Dwell is not valid. Nothing is sent.' }; }
}

/** Status 0 means that no answer came. */
export interface Answer { status: number; body: string; retryAfter?: string | null; etag?: string | null }
export type Request = 'batch' | 'consent' | 'identify' | 'feedback' | 'config';
export type Verdict = { do: 'delete' | 'drop' | 'split' | 'back_off' | 'fresh' | 'new_visitor' | 'save' | 'keep' } | { do: 'wait'; seconds: number };

/** Whether a 403 gives this reason. */
export const because = ({ status, body }: Answer, word: string) => { const b = parse(body); return status === 403 && isGroup(b) && b.error === word; };
/** Whether a list in the answer has this. A list that is missing refuses nothing. */
export const lists = ({ body }: Answer, list: string, what: string | null) => { const b = parse(body), all = isGroup(b) ? b[list] : null; return Array.isArray(all) && all.includes(what); };

/** What to do after an answer. `id` is the batch, visitor or feedback that a real answer names. */
export function judge(request: Request, answer: Answer, id?: string): Verdict {
  const { status } = answer;
  if (status === 200) {
    const body = parse(answer.body);
    if (!isGroup(body)) return { do: 'back_off' };
    if (request === 'config') return { do: isGroup(body.values) ? 'save' : 'back_off' };
    return { do: body[{ batch: 'batch', consent: 'install', identify: 'visitor', feedback: 'id' }[request]] === id ? 'delete' : 'back_off' };
  }
  if (status === 304 && request === 'config') return { do: 'keep' };
  if (status === 409 && request === 'identify') return { do: 'new_visitor' };
  if (request === 'identify' && because(answer, 'expired')) return { do: 'fresh' };
  if (status === 403 && request === 'identify' || status === 422 && request !== 'batch' && request !== 'config') return { do: 'drop' };
  if (status === 401 || status === 403) return { do: 'wait', seconds: DAY };
  if (status === 413 && request === 'batch') return { do: 'split' };
  if ((status === 429 || status === 503) && /^\s*\d+\s*$/.test(answer.retryAfter ?? '')) return { do: 'wait', seconds: Math.min(Math.max(Number(answer.retryAfter), 1), DAY) };
  return { do: 'back_off' };
}

/** Seconds to wait. The random part spreads out all the devices that want to send when Dwell returns. */
export const pause = (verdict: Verdict, failures: number, random: number) =>
  verdict.do === 'wait' ? verdict.seconds * (1 + random / 2) : Math.min(10 * 2 ** (failures - 1), 3600) * (1 + random) / 2;
