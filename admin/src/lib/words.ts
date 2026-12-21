import type { Kind, Platform, Role, Rule } from './api.ts';

export const PLATFORM: Record<Platform, string> = { web: 'Web', desktop: 'Desktop', android: 'Android' };
export const ROLE: Record<Role, string> = { viewer: 'Can look', editor: 'Can change', owner: 'Owner' };
export const KIND: Record<Kind, string> = { switch: 'On or off', number: 'Number', text: 'Text', json: 'Code, for developers' };

export const number = (n: number) => n.toLocaleString('en');
export const when = (at: string) => new Date(at).toLocaleString('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
/** `day` is a date without a time. Read as UTC and shown as UTC, so it never moves by one. */
export const dayName = (day: string) => new Date(`${day}T00:00:00Z`).toLocaleDateString('en-GB', { timeZone: 'UTC', weekday: 'short', day: 'numeric', month: 'short' });
export function country(code: string): string {
  try { return new Intl.DisplayNames('en', { type: 'region' }).of(code) ?? code; } catch { return code; }
}

/** Percent more or less than before. Without anybody before there is nothing to compare with. */
export const change = (now: number, before: number) => before ? Math.round((now - before) / before * 100) : null;

export function say(value: unknown): string {
  if (typeof value === 'boolean') return value ? 'On' : 'Off';
  if (value === '') return 'No text';
  return typeof value === 'object' ? JSON.stringify(value) : String(value);
}

/** One line of a control in words, for example "Web or Android, version 2.4.0 or newer, 50% of people". */
export function sayRule(r: Rule): string {
  return [
    r.platforms.map(p => PLATFORM[p]).join(' or '),
    r.from && r.below ? `versions from ${r.from} to before ${r.below}` : r.from ? `version ${r.from} or newer` : r.below ? `versions before ${r.below}` : '',
    r.countries.map(country).join(' or '),
    r.percent < 100 ? `${r.percent}% of people` : '',
  ].filter(Boolean).join(', ') || 'Everyone';
}

/** The name developers use for a new control: "Export to PDF!" becomes export_to_pdf. */
export const keyFor = (name: string) => name.toLowerCase().normalize('NFD').replace(/[^a-z0-9]+/g, '_').replace(/^[_0-9]+|_+$/g, '').slice(0, 60);

const CHANGES: Record<string, string> = {
  'app.create': 'Added an app', 'key.create': 'Made a new key', 'key.revoke': 'Switched off a key',
  'control.create': 'Made a control', 'control.change': 'Changed a control', 'control.remove': 'Deleted a control', 'feedback.remove': 'Deleted feedback',
  'member.join': 'Joined the team', 'member.create': 'Added a person', 'member.change': 'Changed what a person may do', 'member.remove': 'Removed a person', 'member.new-link': 'Made a new sign-in link', 'member.return': 'Came back with a new link',
  'invite.create': 'Invited a person', 'invite.cancel': 'Cancelled an invite', 'password.change': 'Changed their password',
  'provider.add': 'Added a login service', 'provider.secret': 'Replaced the secret of a login service', 'provider.remove': 'Removed a login service', 'identity.connect': 'Connected a login service', 'identity.disconnect': 'Disconnected a login service',
};
export const sayChange = (action: string) => CHANGES[action] ?? action;
