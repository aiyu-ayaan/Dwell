// A ready dialog around `dwell.feedback`. It uses only that one public function and works behind the bridge too.
import { type Dwell } from './core.ts';
import { type Kind, MAX_MESSAGE, goodFeedback, letters } from './rules.ts';

export interface Feedback { kind: Kind; score: number | null; message: string }

const ENGLISH = {
  title: 'Send feedback', close: 'Close', send: 'Send', optional: '(optional)',
  kind: 'What is it about?', problem: 'Problem', idea: 'Idea', rating: 'Rating', other: 'Other',
  askProblem: 'What went wrong?', askIdea: 'What would you like to have?', askRating: 'What is the reason?', askOther: 'What would you like to say?',
  score: 'How do you like it?', scoreLow: 'Not at all', scoreHigh: 'Very much', scoreClear: 'Clear',
  privacy: 'Please leave out names, addresses and passwords.',
  /** `{count}` is a number. Behind the words it needs no singular. */
  lettersLeft: 'Letters left: {count}', lettersOver: 'Letters too many: {count}',
  needScore: 'Choose a number from 1 to 5.', needMessage: 'Write a few words first.', failed: 'This could not be saved. Try again.',
  thanks: 'Thank you', onItsWay: 'Your feedback is on its way.', offline: 'You are offline. Your feedback goes out as soon as there is a connection.',
};
export type FeedbackTexts = typeof ENGLISH;

export interface FeedbackOptions {
  /** What is offered, in this order. With one there is nothing to choose. Starts as problem, idea, rating. */
  kinds?: Kind[];
  /** Chosen at first. Starts as the first of `kinds`. */
  kind?: Kind;
  /** For kinds other than rating. A rating always needs one. Starts as `hidden`. */
  score?: 'hidden' | 'optional';
  /** For a rating. The others always need one. Starts as `optional`. */
  message?: 'optional' | 'hidden';
  /** Any words to change, for example for another language. */
  texts?: Partial<FeedbackTexts>;
  onSent?: (feedback: Feedback) => void;
  onClose?: () => void;
  /** Draw the form yourself. The dialog shows the element that this gives, with the styles of your page, and does the rest. It is called once. */
  render?: (form: FeedbackForm, close: () => void) => HTMLElement;
}

export type FeedbackProblem = 'score' | 'message' | 'long' | 'failed';

/** What somebody fills in, for a form of your own. It checks, sends and keeps what was not sent. */
export interface FeedbackForm {
  readonly kinds: readonly Kind[];
  readonly kind: Kind;
  readonly score: number | null;
  readonly message: string;
  /** Below zero when the text is too long. */
  readonly lettersLeft: number;
  /** Whether the kind that is chosen asks for a number, and for a text. */
  readonly hasScore: boolean;
  readonly hasMessage: boolean;
  setKind(kind: Kind): void;
  setScore(score: number | null): void;
  setMessage(message: string): void;
  /** An empty list: it was taken and is on its way. Otherwise what is wrong, and nothing was sent. */
  send(): FeedbackProblem[];
}

// The page can set the --dwell-… variables and `color-scheme` on `dwell-feedback`, and reach each part with ::part().
// Nothing else of the page's look comes in. `medium` is the text size that the person chose in the browser, whatever the page does to `rem`.
const LOOK = `
.look {
  all: initial; color-scheme: inherit; font: 400 medium/1.5 var(--dwell-font, system-ui, sans-serif); -webkit-text-size-adjust: 100%; text-size-adjust: 100%;
  --ink: var(--dwell-ink, #15161a); --soft: var(--dwell-soft, #5b606e); --panel: var(--dwell-panel, #fff); --line: var(--dwell-line, #7a7f8c); --hover: var(--dwell-hover, #eceef2);
  --accent: var(--dwell-accent, var(--ink)); --on-accent: var(--dwell-on-accent, var(--panel)); --bad: var(--dwell-bad, #b3261e); --focus: var(--dwell-focus, #1d6fe8); --back: rgb(10 10 12 / .5);
  --radius: var(--dwell-radius, 8px);
}
@supports (color: light-dark(red, red)) {
  .look {
    --ink: var(--dwell-ink, light-dark(#15161a, #f4f4f2)); --soft: var(--dwell-soft, light-dark(#5b606e, #a9acb8)); --panel: var(--dwell-panel, light-dark(#fff, #1d1e22)); --line: var(--dwell-line, light-dark(#7a7f8c, #777b88));
    --hover: var(--dwell-hover, light-dark(#eceef2, #34363e)); --bad: var(--dwell-bad, light-dark(#b3261e, #ff9a94)); --focus: var(--dwell-focus, light-dark(#1d6fe8, #8cbcff)); --back: light-dark(rgb(10 10 12 / .5), rgb(0 0 0 / .65));
  }
}
* { box-sizing: border-box; }
[hidden] { display: none !important; }
dialog {
  --edge: min(1em, 4vw);
  width: min(27em, 100vw - 2 * var(--edge)); max-width: none; max-height: calc(100dvh - 2 * var(--edge)); margin: auto; padding: min(1.25em, 5vw); overflow: auto; overscroll-behavior: contain;
  border: 1px solid color-mix(in srgb, var(--line) 45%, transparent); border-radius: calc(var(--radius) * 1.5); background: var(--panel); color: var(--ink);
  overflow-wrap: break-word; box-shadow: 0 12px 32px rgb(0 0 0 / .28);
}
dialog::backdrop { background: var(--back); }
header { display: flex; align-items: center; justify-content: space-between; gap: .5em; margin: -.375em -.5em .75em 0; }
h2 { flex: 1; min-width: 0; margin: 0; font-size: max(1em, min(1.1875em, 8vw)); font-weight: 640; line-height: 1.3; }
h2, .row span, .ends span { hyphens: auto; }
h2:focus { outline: none; }
button { font: inherit; color: inherit; cursor: pointer; touch-action: manipulation; border: 0; border-radius: var(--radius); min-height: 44px; }
.close { flex: none; width: 44px; padding: 0; background: none; display: grid; place-items: center; }
.close:hover { background: var(--hover); }
svg { width: min(1.125em, 28px); height: min(1.125em, 28px); stroke: currentColor; stroke-width: 1.75; stroke-linecap: round; fill: none; }
form, .sent { display: grid; grid-template-columns: minmax(0, 1fr); gap: 1.125em; }
.top { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 1em; margin-bottom: .5em; }
.ask { min-width: 0; font-size: .9375em; font-weight: 560; }
.optional, .hint { color: var(--soft); font-weight: 400; }
/* As high as a finger needs, without moving the lines around it. */
.clear { min-width: 44px; margin: -10px 0; padding: 0; text-align: end; background: none; font-size: .875em; text-decoration: underline; text-underline-offset: .2em; }
.clear:hover { text-decoration-thickness: 2px; }
/* One frame that is divided, for the kinds and for the numbers. The dividers are the gaps, so they are right in a second line too. */
.row { display: flex; flex-wrap: wrap; gap: 1px; overflow: hidden; border: 1px solid var(--line); border-radius: var(--radius); background: color-mix(in srgb, var(--line) 45%, var(--panel)); }
.row label { position: relative; flex: 1 1 auto; min-width: 44px; min-height: 44px; display: grid; place-items: center; padding: .25em .625em; background: var(--panel); font-size: .9375em; text-align: center; cursor: pointer; touch-action: manipulation; }
.row span { min-width: 0; max-width: 100%; }
.row label:hover { background: var(--hover); }
.row label:has(:checked) { background: var(--accent); color: var(--on-accent); font-weight: 560; }
.row input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer; }
.ends { display: flex; justify-content: space-between; gap: 1em; margin-top: .375em; font-size: .8125em; color: var(--soft); }
.ends span { min-width: 0; max-width: 48%; } .ends :last-child { text-align: end; }
textarea { display: block; width: 100%; min-height: min(7.5em, 40dvh); max-height: 40dvh; padding: .625em .75em; resize: vertical; font: inherit; color: inherit; background: transparent; border: 1px solid var(--line); border-radius: var(--radius); }
.hint { display: flex; flex-wrap: wrap; justify-content: space-between; gap: .125em 1em; margin: .5em 0 0; font-size: .8125em; }
.hint span { min-width: 0; }
.error { margin: .5em 0 0; font-size: .875em; font-weight: 560; color: var(--bad); }
.wrong .row, .wrong textarea, .over { border-color: var(--bad); }
.send { justify-self: end; min-width: 7em; max-width: 100%; padding: .5em min(1.25em, 5vw); background: var(--accent); color: var(--on-accent); font-weight: 560; }
.send:hover { background: color-mix(in srgb, var(--accent) 86%, var(--panel)); }
.sent p { margin: 0; }
/* An own form: the page's font and colours come through, and the page draws the panel. */
.look.own { all: unset; color-scheme: inherit; }
.own dialog { width: auto; max-width: calc(100vw - 2 * var(--edge)); padding: 0; border: 0; background: none; box-shadow: none; color: inherit; font: inherit; }
button:focus-visible, textarea:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
.row label:has(:focus-visible) { outline: 2px solid var(--focus); outline-offset: -2px; box-shadow: inset 0 0 0 4px var(--panel); }
/* Near the top on a phone, so the keyboard does not cover the field. */
@media (max-width: 480px) { dialog { margin-top: max(var(--edge), env(safe-area-inset-top)); } .send { justify-self: stretch; } }
@media (prefers-reduced-motion: no-preference) {
  dialog { transition: opacity .14s ease-out, translate .14s ease-out; }
  @starting-style { dialog[open] { opacity: 0; translate: 0 .5em; } }
}
@media (forced-colors: active) {
  button:not(.clear) { border: 1px solid ButtonBorder; } .row { gap: 0; } .row label { border: 1px solid ButtonBorder; }
  .row label:has(:checked) { forced-color-adjust: none; background: Highlight; color: HighlightText; }
}
`;

type Child = Node | string;
/** The app's words only ever become text, never HTML. */
function el<K extends keyof HTMLElementTagNameMap>(name: K, set: Partial<Omit<HTMLElementTagNameMap[K], 'part'>> & { part?: string } = {}, ...children: Child[]): HTMLElementTagNameMap[K] {
  const { part, ...rest } = set, e = Object.assign(document.createElement(name), rest);
  if (part) e.setAttribute('part', part);
  e.append(...children);
  return e;
}

function cross() {
  const make = (name: string) => document.createElementNS('http://www.w3.org/2000/svg', name), svg = make('svg'), path = make('path');
  svg.setAttribute('viewBox', '0 0 18 18'); svg.setAttribute('aria-hidden', 'true');
  path.setAttribute('d', 'M4 4l10 10M14 4L4 14');
  svg.append(path);
  return svg;
}

/** What somebody wrote and did not send yet, until the page goes away. */
const drafts = new WeakMap<object, Feedback>();
let open: { host: HTMLElement; present(): void; close(): void; ended(): void } | undefined;

/** The form without any look, for a page of your own. What was not sent is there again the next time. */
export function feedbackForm(dwell: Pick<Dwell, 'feedback'>, options: FeedbackOptions = {}): FeedbackForm {
  const kinds: Kind[] = options.kinds?.length ? options.kinds : ['problem', 'idea', 'rating'], old = drafts.get(dwell);
  const now: Feedback = { score: null, message: '', ...old, kind: [old?.kind, options.kind, kinds[0]].find(k => k && kinds.includes(k))! };
  const keep = () => { if (now.message || now.score !== null) drafts.set(dwell, now); else drafts.delete(dwell); };
  const hasScore = () => now.kind === 'rating' || options.score === 'optional', hasMessage = () => now.kind !== 'rating' || options.message !== 'hidden';
  return {
    kinds,
    get kind() { return now.kind; }, get score() { return now.score; }, get message() { return now.message; },
    get lettersLeft() { return MAX_MESSAGE - letters(now.message); },
    get hasScore() { return hasScore(); }, get hasMessage() { return hasMessage(); },
    setKind(kind) { if (kinds.includes(kind)) { now.kind = kind; keep(); } },
    setScore(score) { now.score = score; keep(); },
    setMessage(message) { now.message = message.replaceAll('\0', ''); keep(); },
    send() {
      const sent: Feedback = { kind: now.kind, score: hasScore() ? now.score : null, message: hasMessage() ? now.message.trim() : '' };
      const wrong: FeedbackProblem[] = [];
      if (sent.kind === 'rating' && sent.score === null) wrong.push('score');
      if (hasMessage() && letters(now.message) > MAX_MESSAGE) wrong.push('long');
      else if (sent.kind !== 'rating' && !sent.message) wrong.push('message');
      if (wrong.length) return wrong;
      if (!goodFeedback(sent.kind, sent.score, sent.message) || !dwell.feedback(sent.kind, sent.score, sent.message)) return ['failed'];
      now.message = ''; now.score = null; keep();
      options.onSent?.(sent);
      return [];
    },
  };
}

/** Opens the dialog and gives a function that closes it. While one is open, another call changes nothing. */
export function openFeedback(dwell: Pick<Dwell, 'feedback'>, options: FeedbackOptions = {}): () => void {
  if (typeof document === 'undefined') return () => {};
  if (open?.host.isConnected) { const { present, close } = open; present(); return close; }
  open?.ended(); // the page took it away without closing it
  const text = { ...ENGLISH, ...options.texts }, state = feedbackForm(dwell, options), kinds = state.kinds, now = state;
  const before = document.activeElement as HTMLElement | null, host = document.createElement('dwell-feedback'), root = host.attachShadow({ mode: 'open' }), look = el('div', { className: 'look' });
  host.style.setProperty('display', 'contents', 'important'); // pages hide what they do not know, and an invisible dialog still blocks them
  // Letters that somebody types here are no shortcuts of the page.
  for (const name of ['keydown', 'keypress', 'keyup']) look.addEventListener(name, event => event.stopPropagation());
  try {
    const sheet = new CSSStyleSheet(); // a strict Content-Security-Policy allows this one, not a style element
    sheet.replaceSync(LOOK);
    root.adoptedStyleSheets = [sheet];
  } catch { root.append(el('style', { textContent: LOOK })); }

  const choice = (name: string, value: string, label: string, checked: boolean, pick: () => void) => {
    const input = el('input', { type: 'radio', name, value, checked });
    input.addEventListener('click', pick);
    return el('label', { part: `choice ${name}` }, input, el('span', {}, label));
  };
  const group = (part: string, title: Child[], more: Child[], row: HTMLElement, ...rest: Child[]) => {
    const e = el('div', { part }, el('div', { className: 'top' }, el('span', { id: part, className: 'ask', part: 'label' }, ...title), ...more), row, ...rest);
    e.setAttribute('role', 'radiogroup'); e.setAttribute('aria-labelledby', part);
    return e;
  };
  const mistake = (id: string) => el('p', { id, className: 'error', part: 'error', hidden: true, role: 'alert' });
  const optional = () => el('span', { className: 'optional' }, ` ${text.optional}`);

  const kindRow = el('div', { className: 'row' }, ...kinds.map(k => choice('kind', k, text[k], k === now.kind, () => { now.setKind(k); show(); })));
  const scoreError = mistake('score-error'), scoreOptional = optional();
  const scoreRow = el('div', { className: 'row' }, ...[1, 2, 3, 4, 5].map(n => choice('score', String(n), String(n), n === now.score, () => { now.setScore(n); wrong(scores, scoreError); clearable(); })));
  const numbers = [...scoreRow.querySelectorAll('input')], clear = el('button', { type: 'button', className: 'clear', part: 'clear' }, text.scoreClear);
  // The words at the ends say what the numbers mean, also to somebody who hears them.
  numbers[0]!.setAttribute('aria-label', `1, ${text.scoreLow}`); numbers[4]!.setAttribute('aria-label', `5, ${text.scoreHigh}`);
  clear.addEventListener('click', () => { now.setScore(null); for (const n of numbers) n.checked = false; clearable(); numbers[0]!.focus(); });
  const clearable = () => { clear.hidden = now.score === null || now.kind === 'rating'; };
  const scores = group('score', [text.score, scoreOptional], [clear], scoreRow, el('div', { className: 'ends' }, el('span', {}, text.scoreLow), el('span', {}, text.scoreHigh)), scoreError);

  const ask = el('span'), messageOptional = optional(), messageError = mistake('message-error'), count = el('span', { part: 'count' });
  const area = el('textarea', { id: 'message', part: 'field', rows: 5, value: now.message, autocomplete: 'off' });
  area.setAttribute('aria-describedby', 'message-error hint');
  area.addEventListener('input', () => { now.setMessage(area.value); wrong(message, messageError); counted(); });
  const message = el('div', {}, el('div', { className: 'top' }, el('label', { className: 'ask', part: 'label', htmlFor: 'message' }, ask, messageOptional)), area, messageError, el('p', { id: 'hint', className: 'hint', part: 'hint' }, el('span', {}, text.privacy), count));

  const failure = mistake('failure');
  const form = el('form', { noValidate: true, part: 'form' }, ...kinds.length > 1 ? [group('kinds', [text.kind], [], kindRow)] : [], scores, message, failure, el('button', { type: 'submit', className: 'send', part: 'send' }, text.send));
  const title = el('h2', { id: 'title', part: 'title', tabIndex: -1 }, text.title), x = el('button', { type: 'button', className: 'close', part: 'close', ariaLabel: text.close }, cross());
  const dialog = el('dialog', { part: 'dialog' }, el('header', { part: 'header' }, title, x), form);
  dialog.setAttribute('aria-labelledby', 'title');

  function wrong(field: HTMLElement, error: HTMLElement, why = '') {
    error.textContent = why; error.hidden = !why;
    field.classList.toggle('wrong', !!why);
    if (field === message) area.setAttribute('aria-invalid', String(!!why));
    else field.setAttribute('aria-describedby', why && error.id);
  }
  function counted() {
    const left = MAX_MESSAGE - letters(now.message);
    count.hidden = left > MAX_MESSAGE / 10;
    count.textContent = (left < 0 ? text.lettersOver : text.lettersLeft).replace('{count}', String(Math.abs(left)));
    area.classList.toggle('over', left < 0);
    return left;
  }
  function show() {
    const rating = now.kind === 'rating';
    ask.textContent = { problem: text.askProblem, idea: text.askIdea, rating: text.askRating, other: text.askOther }[now.kind];
    scores.hidden = !now.hasScore; message.hidden = !now.hasMessage;
    scoreOptional.hidden = rating; messageOptional.hidden = !rating;
    wrong(scores, scoreError); wrong(message, messageError); failure.hidden = true;
    clearable(); counted();
  }

  form.addEventListener('submit', event => {
    event.preventDefault();
    const problems = now.send();
    if (problems.includes('score')) wrong(scores, scoreError, text.needScore);
    if (problems.includes('long')) { wrong(message, messageError, text.lettersOver.replace('{count}', String(-now.lettersLeft))); count.hidden = true; }
    if (problems.includes('message')) wrong(message, messageError, text.needMessage);
    if (!scoreError.hidden) return numbers[0]!.focus();
    if (!messageError.hidden) return area.focus();
    if (problems.length) { failure.textContent = text.failed; failure.hidden = false; return; }
    const done = el('button', { type: 'button', className: 'send', part: 'send' }, text.close);
    done.addEventListener('click', () => close());
    title.textContent = text.thanks;
    form.replaceWith(el('div', { className: 'sent', part: 'sent' }, el('p', { id: 'sent' }, navigator.onLine ? text.onItsWay : text.offline), done));
    title.setAttribute('aria-describedby', 'sent');
    title.focus();
  });
  area.addEventListener('keydown', event => { if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) form.requestSubmit(); });

  // Only a press that also starts outside closes: marking text can end there.
  let outside = false;
  dialog.addEventListener('pointerdown', event => { outside = event.target === dialog && away(event); });
  dialog.addEventListener('click', event => { if (outside && event.target === dialog && away(event)) close(); });
  const away = ({ clientX: x, clientY: y }: MouseEvent) => { const r = dialog.getBoundingClientRect(); return x < r.left || x > r.right || y < r.top || y > r.bottom; };
  // The event is for Escape. Browsers hold it back while the page is not drawn, so the other ways do not wait for it.
  const close = () => { dialog.close(); ended(); };
  x.addEventListener('click', close);
  dialog.addEventListener('close', ended);
  let gone = false;
  function ended() {
    if (gone) return;
    gone = true;
    host.remove(); open = undefined;
    if (before?.isConnected) before.focus();
    options.onClose?.();
  }

  if (options.render) {
    const own = options.render(state, () => close());
    dialog.replaceChildren(el('slot'));
    look.classList.add('own');
    dialog.removeAttribute('aria-labelledby');
    dialog.setAttribute('aria-label', text.title);
    host.append(own);
  } else show();
  look.append(dialog); root.append(look);
  document.body.append(host);
  open = { host, present, close, ended };
  present();
  return close;

  /** Also puts it back in front when the page moved it, which makes it an ordinary part of the page. */
  function present() {
    if (dialog.matches(':modal')) return;
    dialog.removeAttribute('open'); // `close()` would tell that it was closed
    dialog.showModal();
    const { width, height } = dialog.getBoundingClientRect();
    if (!width || !height) { // it would block the page, and nobody could see why
      console.error('Dwell: the feedback dialog was closed, because a style of this page hides it. Look for display: none on body or dwell-feedback::part(dialog).');
      return close();
    }
    if (options.render) return host.querySelector<HTMLElement>('input:checked, input, textarea, select, button, [tabindex]')?.focus();
    if (!form.isConnected) return title.focus();
    const row = kinds.length > 1 ? kindRow : state.hasScore ? scoreRow : null;
    (row?.querySelector<HTMLElement>(':checked') ?? row?.querySelector('input') ?? area).focus();
  }
}
