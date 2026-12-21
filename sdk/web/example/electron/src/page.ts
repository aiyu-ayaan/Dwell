// The page has no client of its own. It asks the one in the main process, with the same functions.
// "/sdk/" is dwell-sdk, served by main.ts. With a bundler: import { connectDwell } from 'dwell-sdk/bridge'.
import { connectDwell } from '/sdk/bridge.js';
import { openFeedback } from '/sdk/feedback.js';

declare global { interface Window { example: { call(method: string, args: unknown[]): Promise<unknown>; token(): Promise<string> } } }

const $ = (id: string) => document.getElementById(id)!, on = (id: string, run: () => unknown) => $(id).addEventListener('click', async () => { await run(); await show(); });
const dwell = await connectDwell(window.example.call);

// 2. Consent. Before a yes nothing is recorded, so Overview and Reports stay empty for this person.
const signedIn = () => localStorage.getItem('user') === '7';
const identify = async () => { if (signedIn()) dwell.identify(await window.example.token()); };
function answer(yes: boolean) {
  localStorage.setItem('answer', yes ? 'yes' : 'no');
  dwell.setConsent(yes);
  if (yes) return identify(); // before the consent it did nothing
}
on('yes', () => answer(true)); on('no', () => answer(false));

// 3. Events
on('open', () => dwell.track('document_opened'));
on('export', () => dwell.track('document_exported', { format: 'pdf' }));

// 4. and 5. Sign-in and sign-out
on('sign-in', () => { localStorage.setItem('user', '7'); return identify(); });
on('sign-out', () => { localStorage.removeItem('user'); dwell.reset(); });

// 6. Controls
dwell.config.onChange(show);
on('ask', () => dwell.config.refresh()); on('apply', () => dwell.config.apply());

// 7. Feedback, with the same dialog as on a website
on('feedback', () => openFeedback(dwell, { onClose: show }));

// 8. Status
async function show() {
  $('greeting').textContent = dwell.config.text('greeting');
  $('export').hidden = !dwell.config.bool('export_button');
  $('question').hidden = localStorage.getItem('answer') !== null;
  $('status').textContent = JSON.stringify({ ...await dwell.status(), controls: dwell.config.info() }, null, 2);
}
void identify(); void show(); setInterval(show, 2000);
