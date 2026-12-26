// A small website that uses all of the library. An app imports from 'dwell-sdk' and 'dwell-sdk/feedback' instead.
import { openFeedback } from '../../src/feedback.ts';
import { createDwell } from '../../src/index.ts';

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const on = (id: string, run: () => void) => $(id).addEventListener('click', run);
const asked = new URLSearchParams(location.search);

/** The browser can refuse to keep anything. Then an answer counts until the page is left. */
const page = new Map<string, string>(), kept = {
  get(key: string) { try { return localStorage.getItem(key); } catch { return page.get(key) ?? null; } },
  set(key: string, value: string) { try { localStorage.setItem(key, value); } catch { page.set(key, value); } },
  remove(key: string) { try { localStorage.removeItem(key); } catch { page.delete(key); } },
};

// 1. Start. This never waits for the network.
// `login` says who is signed in, so the app calls neither identify nor reset. The backend makes the token, see serve.ts.
const user = () => kept.get('user');
let loginChanged = () => {};
const dwell = createDwell({
  url: asked.get('url') ?? 'http://localhost:4401', appKey: asked.get('key') ?? 'app_example', version: '1.0.0',
  login: {
    token: async () => user() ? (await fetch(`/token?sub=${user()}`)).text() : null,
    onChange: changed => { loginChanged = changed; },
  },
  controls: {
    defaults: { greeting: 'Field notes', note_limit: 5, export_button: true },
    refreshSeconds: 60, apply: asked.has('at_once') ? 'at_once' : 'next_start', details: { signed_in: false },
  },
});

// 2. Consent. Until somebody says yes, nothing is recorded, and Overview and Reports stay empty for them.
const consent = () => kept.get('answer');
function answer(yes: boolean) {
  kept.set('answer', yes ? 'yes' : 'no');
  dwell.setConsent(yes); // a no after a yes also deletes what still waits on this device
  show();
}
on('yes', () => answer(true)); on('no', () => answer(false));
on('change', () => { kept.remove('answer'); show(); $('yes').focus(); });

// 3. What people do. Say what happened, never what they wrote.
const notes: string[] = [];
$<HTMLFormElement>('note').addEventListener('submit', event => {
  event.preventDefault();
  const field = $<HTMLInputElement>('text'), text = field.value.trim(), limit = dwell.config.wholeNumber('note_limit');
  $('limit').textContent = notes.length >= limit ? `Here you can keep ${limit} notes.` : '';
  if (!text || notes.length >= limit) return;
  notes.push(text); field.value = '';
  dwell.track('note_added', { words: text.split(/\s+/).length, notes: notes.length });
  show();
});
on('export', () => {
  const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([notes.join('\n')])), download: 'notes.txt' });
  link.click(); URL.revokeObjectURL(link.href);
  dwell.track('notes_exported', { format: 'text', notes: notes.length });
});

// 4. and 5. Sign-in and sign-out. Only tell the library that something changed. It asks `login` above.
on('sign-in', () => { kept.set('user', '7'); loginChanged(); dwell.setDetails({ signed_in: true }); show(); });
on('sign-out', () => { kept.remove('user'); loginChanged(); dwell.setDetails({ signed_in: false }); show(); });

// 6. Controls. Reading is instant and always gives a value.
dwell.config.onChange(show);
on('ask', async () => { $('limit').textContent = `Controls: ${await dwell.config.refresh()}.`; show(); });
on('apply', async () => { await dwell.config.apply(); show(); });

// 7. Feedback. Works without consent, because people send it on purpose.
on('feedback', () => openFeedback(dwell, { kinds: ['problem', 'idea', 'rating', 'other'], score: 'optional', onSent: show, onClose: show }));

// The same with a form that this page draws, with its own styles.
on('feedback-own', () => openFeedback(dwell, { kinds: ['idea'], onSent: show, render(form, close) {
  const box = document.createElement('div'), text = Object.assign(document.createElement('textarea'), { value: form.message, rows: 4 }), problem = document.createElement('p');
  const send = Object.assign(document.createElement('button'), { type: 'button', textContent: 'Send my idea' });
  // A finger needs a way out. Escape and a press outside work too.
  const no = Object.assign(document.createElement('button'), { type: 'button', textContent: 'Not now' });
  no.addEventListener('click', close);
  box.className = 'own';
  text.setAttribute('aria-label', 'Your idea');
  problem.setAttribute('role', 'alert');
  text.addEventListener('input', () => form.setMessage(text.value));
  send.addEventListener('click', () => { if (form.send().length) problem.textContent = 'Write a few words first.'; else close(); });
  box.append(text, problem, send, no);
  return box;
} }));

// 8. Status, for a page that only the team sees.
on('flush', async () => { await dwell.flush(); show(); });

async function show() {
  $('consent').hidden = consent() !== null;
  $('answer').textContent = consent() === 'yes' ? 'We count how you use this page.' : consent() === 'no' ? 'We do not count how you use this page.' : 'You have not answered yet.';
  $('who').textContent = user() ? `Signed in as user ${user()}.` : 'Not signed in.';
  $('sign-in').hidden = !!user(); $('sign-out').hidden = !user();
  $('greeting').textContent = dwell.config.text('greeting');
  $('export').hidden = !dwell.config.bool('export_button');
  $('notes').replaceChildren(...notes.map(note => Object.assign(document.createElement('li'), { textContent: note })));
  const status = await dwell.status(), info = dwell.config.info(), time = (at: number | null) => at ? new Date(at).toLocaleTimeString() : 'never';
  $('apply').hidden = !info.waiting;
  const lines = {
    'Consent': status.consent ? 'yes' : 'no', 'Events waiting': status.waiting, 'Links and feedback waiting': status.messages, 'Lost events': Object.values(status.dropped).reduce((a, b) => a + b),
    'Last sent': time(status.lastSent), 'Problem': status.problem ?? 'none', 'Saved on this device': status.saved ? 'yes' : 'no', 'Controls from': time(info.lastAnswer), 'New values waiting': info.waiting ? 'yes' : 'no',
  };
  $('status').replaceChildren(...Object.entries(lines).flatMap(([name, value]) => [Object.assign(document.createElement('dt'), { textContent: name }), Object.assign(document.createElement('dd'), { textContent: String(value) })]));
}
if (user()) dwell.setDetails({ signed_in: true });
void show(); setInterval(show, 2000);
