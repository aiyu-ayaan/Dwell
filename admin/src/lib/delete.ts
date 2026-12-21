import { api, message, type App } from './api';
import { note } from './toast.svelte';
import { number } from './words';
import type { Ask } from '../components/Confirm.svelte';

const count = (n: number, one: string, many: string) => `${number(n)} ${n === 1 ? one : many}`;

/** Asks with the real numbers of what is lost. Without them it does not ask at all. */
export async function deleteApp(app: App, confirm: { show: (ask: Ask) => void }, done: () => unknown) {
  let size: { events: number; people: number; feedback: number; controls: number; keys: number };
  try { size = await api('GET', `/apps/${app.id}/size`); } catch (e) { note(message(e)); return; }
  confirm.show({
    title: `Delete ${app.name}`, type: app.name, yes: 'Delete this app',
    text: `This deletes ${app.name} from Dwell for the whole team. The app on people's devices keeps working, but nothing it sends is saved any more, and it falls back to the values built into it. These are lost:`,
    lost: [`${count(size.events, 'event', 'events')} of ${count(size.people, 'person', 'people')}`, count(size.feedback, 'piece of feedback', 'pieces of feedback'), `${count(size.controls, 'control', 'controls')}, with the history`, `${count(size.keys, 'key', 'keys')}. A new app gets a new key, so versions that are installed now can never send again`],
    act: async () => { await api('DELETE', `/apps/${app.id}`, { confirm: app.name }); note(`${app.name} is deleted`); await done(); },
  });
}
