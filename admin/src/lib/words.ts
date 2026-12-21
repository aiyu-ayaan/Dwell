import type { Field, Kind, Platform, Role, Rule } from './api.ts';

export const PLATFORM: Record<Platform, string> = { web: 'Web', desktop: 'Desktop', android: 'Android' };
export const ROLE: Record<Role, string> = { viewer: 'Can look', editor: 'Can change', owner: 'Owner' };
export const KIND: Record<Kind, string> = { switch: 'On or off', number: 'Number', text: 'Text', json: 'Code, for developers' };

export const PLATFORMS = Object.keys(PLATFORM) as Platform[];

const INT_FORMAT = new Intl.NumberFormat('en', { maximumFractionDigits: 0 });
const DECIMAL_FORMAT = new Intl.NumberFormat('en', { maximumFractionDigits: 2 });
const VERSION_COLLATOR = new Intl.Collator('en', { numeric: true });
const WHEN_FORMAT = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const DAY_FORMAT = new Intl.DateTimeFormat('en-GB', { timeZone: 'UTC', weekday: 'short', day: 'numeric', month: 'short' });
const REGION_NAMES = new Intl.DisplayNames('en', { type: 'region' });

export const number = (n: number) => INT_FORMAT.format(Math.round(n) || 0);
export const percent = (part: number, all: number) => { const p = all ? part / all * 100 : 0; return p > 0 && p < 1 ? 'under 1%' : `${Math.round(p)}%`; };
/** A share without the percent sign: "94 of 100". */
export const outOf = (part: number, all: number) => { const p = all ? part / all * 100 : 0; return p > 0 && p < 1 ? 'Under 1 of 100' : `${Math.round(p)} of 100`; };
/** Seconds in words: 40 sec, 5 min, 1 h 20 min. */
export function duration(seconds: number): string {
  if (seconds < 60) return `${Math.round(seconds)} sec`;
  const m = Math.round(seconds / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`;
}
/** What developers call it, made readable: document_exported becomes Document exported. */
export const sayEvent = (name: string) => { const words = name.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[_\-.\s]+/g, ' ').trim().toLowerCase(); return words ? words[0].toUpperCase() + words.slice(1) : name; };
/** The newest of several versions, by numbers: 2.10 is newer than 2.9. */
export const newest = (versions: string[]) => versions.reduce((a, b) => VERSION_COLLATOR.compare(b, a) > 0 ? b : a, '');
export const when = (at: string) => WHEN_FORMAT.format(new Date(at));
/** `day` is a date without a time. Read as UTC and shown as UTC, so it never moves by one. */
export const dayName = (day: string) => DAY_FORMAT.format(new Date(`${day}T00:00:00Z`));
export function country(code: string): string {
  try { return REGION_NAMES.of(code) ?? code; } catch { return code; }
}

/** Percent more or less than before. Without anybody before there is nothing to compare with. */
export const change = (now: number, before: number) => before ? Math.round((now - before) / before * 100) : null;

export function say(value: unknown, unit = ''): string {
  if (typeof value === 'boolean') return value ? 'On' : 'Off';
  if (value === '') return 'No text';
  return typeof value === 'object' ? JSON.stringify(value) : `${value}${unit && ` ${unit}`}`;
}

export const FIELD_KIND: Record<NonNullable<Field['kind']>, string> = { text: 'Text', number: 'Number', switch: 'Yes or no', json: 'List', mixed: 'Several kinds' };
export const decimal = (n: number) => DECIMAL_FORMAT.format(n);
export const nameField = (f: { key: string; name: string }) => f.name || sayEvent(f.key);
/** A value of a custom field. A control is on or off, but a detail is yes or no. */
export const sayField = (value: unknown, unit = ''): string => typeof value === 'boolean' ? value ? 'Yes' : 'No' : typeof value === 'number' ? `${decimal(value)}${unit && ` ${unit}`}` : say(value);

/** One line of a control in words, for example "Web or Android, version 2.4.0 or newer, 50% of people". */
export function sayRule(r: Rule): string {
  return [
    r.platforms.map(p => PLATFORM[p]).join(' or '),
    r.from && r.below ? `versions from ${r.from} to before ${r.below}` : r.from ? `version ${r.from} or newer` : r.below ? `versions before ${r.below}` : '',
    r.countries.map(country).join(' or '),
    r.percent < 100 ? `${r.percent}% of people` : '',
  ].filter(Boolean).join(', ') || 'Everyone';
}

/** The lines for these devices only. A line for others is left out, and one for some of them gets shorter. */
export const rulesFor = (rules: Rule[], platforms: Platform[]): Rule[] => rules.map(r => ({ ...r, platforms: r.platforms.filter(p => platforms.includes(p)), all: !r.platforms.length }))
  .filter(r => r.all || r.platforms.length).map(({ all: _, ...r }) => r);

/** The name developers use for a new control: "Export to PDF!" becomes export_to_pdf. */
export const keyFor = (name: string) => name.toLowerCase().normalize('NFD').replace(/[^a-z0-9]+/g, '_').replace(/^[_0-9]+|_+$/g, '').slice(0, 60);

const CHANGES: Record<string, string> = {
  'app.create': 'Added an app', 'app.change': 'Changed the settings of an app', 'app.remove': 'Deleted an app', 'person.view': 'Looked at a person', 'person.export': 'Downloaded the data of a person', 'person.remove': 'Deleted a person', 'key.create': 'Made a new key', 'key.revoke': 'Switched off a key', 'sign-in-key.create': 'Made a key to recognise people who sign in', 'sign-in-key.remove': 'Stopped recognising people who sign in',
  'control.create': 'Made a control', 'control.change': 'Changed a control', 'control.remove': 'Deleted a control', 'feedback.remove': 'Deleted feedback', 'field.change': 'Described a custom field', 'field.remove': 'Removed the description of a custom field',
  'member.join': 'Joined the team', 'member.create': 'Added a person', 'member.change': 'Changed what a person may do', 'member.remove': 'Removed a person', 'member.new-link': 'Made a new sign-in link', 'member.return': 'Came back with a new link',
  'invite.create': 'Invited a person', 'invite.cancel': 'Cancelled an invite', 'password.change': 'Changed their password',
  'provider.add': 'Added a login service', 'provider.secret': 'Replaced the secret of a login service', 'provider.remove': 'Removed a login service', 'identity.connect': 'Connected a login service', 'identity.disconnect': 'Disconnected a login service',
};
export const sayChange = (action: string) => CHANGES[action] ?? action;
