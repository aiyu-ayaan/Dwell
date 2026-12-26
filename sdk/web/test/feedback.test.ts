// The feedback dialog in a real Chrome without a window. PICTURES names a folder for pictures of it.
import assert from 'node:assert/strict';
import { type AddressInfo } from 'node:net';
import { after, before, test } from 'node:test';
import { files, listen } from '../example/files.ts';
import { type Tab, chrome, missing } from './chrome.ts';

const skip = missing, pictures = process.env.PICTURES;
let server: Awaited<ReturnType<typeof listen>>, usual: Awaited<ReturnType<typeof chrome>>, large: typeof usual;
before(async () => {
  if (skip) return;
  [server, usual, large] = await Promise.all([listen(0, files), chrome(), chrome({ webkit: { webprefs: { default_font_size: 32, default_fixed_font_size: 26 } } })]);
});
after(async () => { if (!skip) { await Promise.all([usual.stop(), large.stop()]); server.closeAllConnections(); server.close(); } });

async function page(width = 1440, height = 900, browser = usual): Promise<Tab> {
  const tab = await browser.open(''); await tab.size(width, height); await tab.media('light');
  await tab.go(`http://127.0.0.1:${(server.address() as AddressInfo).port}/test/browser/dialog.html`);
  await tab.until('globalThis.start');
  return tab;
}
const FOCUS = `(() => { const e = at?.activeElement ?? document.activeElement; return e.value && e.type === 'radio' ? e.value : e.id || e.className || e.tagName; })()`;
const shown = (part: string) => `(() => { const e = at.querySelector('${part}'); return !!e && e.checkVisibility(); })()`;
const click = (what: string) => `at.querySelector('${what}').click()`;

test('the usual way, only with the keyboard', { skip }, async () => {
  const tab = await page();
  await tab.read('start()');
  assert.equal(await tab.read(FOCUS), 'problem');
  assert.deepEqual(await tab.read(`[...at.querySelectorAll('[part~=kind]')].map(e => e.textContent)`), ['Problem', 'Idea', 'Rating']);
  assert.equal(await tab.read(shown('[part=score]')), false);
  await tab.key('ArrowRight');
  assert.equal(await tab.read(`at.querySelector('label[for=message]').innerText.trim()`), 'What would you like to have?');
  await tab.key('Tab'); assert.equal(await tab.read(FOCUS), 'message');
  await tab.key('Enter', 2);
  assert.deepEqual(await tab.read(`[at.getElementById('message-error').textContent, at.getElementById('message').getAttribute('aria-invalid'), sent.length]`), ['Write a few words first.', 'true', 0]);
  await tab.type('  More colours  ');
  assert.equal(await tab.read(shown('#message-error')), false);
  await tab.key('k'); await tab.key('Tab'); assert.equal(await tab.read(FOCUS), 'send');
  await tab.key('Enter');
  assert.deepEqual(await tab.read('sent'), [['idea', null, 'More colours  k']]);
  assert.deepEqual(await tab.read(`[at.getElementById('title').textContent, at.getElementById('sent').textContent, ${FOCUS}]`), ['Thank you', 'Your feedback is on its way.', 'title']);
  await tab.key('Escape'); await tab.until('!at');
  assert.deepEqual(await tab.read(`[!!at, document.activeElement.id, told]`), [false, 'opener', [{ kind: 'idea', score: null, message: 'More colours  k' }, 'closed']]);
  assert.deepEqual(await tab.read('keys'), [], 'no key reaches the shortcuts of the page');
  assert.deepEqual(tab.errors, []);
  await tab.close();
});

test('a rating, and a number that can be taken back', { skip }, async () => {
  const tab = await page();
  await tab.read(`start({ kinds: ['rating'] })`);
  assert.deepEqual(await tab.read(`[${shown('[part=kinds]')}, ${FOCUS}, ${shown('.clear')}]`), [false, '1', false]);
  const radios = (await tab.tree()).filter(n => n.role === 'radio' || n.role === 'radiogroup').map(n => n.name);
  assert.deepEqual(radios, ['How do you like it?', '1, Not at all', '2', '3', '4', '5, Very much']);
  await tab.key('Enter');
  assert.equal(await tab.read(`at.getElementById('score-error').textContent`), 'Choose a number from 1 to 5.');
  await tab.key(' '); for (let i = 0; i < 3; i++) await tab.key('ArrowRight');
  assert.equal(await tab.read(shown('.clear')), false, 'a rating needs its number');
  await tab.key('Enter');
  assert.deepEqual(await tab.read('sent'), [['rating', 4, '']]);
  await tab.read('stop()');

  await tab.read(`start({ kinds: ['other'], score: 'optional' })`);
  assert.equal(await tab.read(`at.getElementById('score').textContent`), 'How do you like it? (optional)');
  await tab.key(' '); await tab.key('ArrowRight');
  await tab.key('Tab', 8); assert.equal(await tab.read(FOCUS), 'clear');
  await tab.key('Enter');
  assert.deepEqual(await tab.read(`[at.querySelector(':checked')?.value ?? null, ${shown('.clear')}, ${FOCUS}, at.getElementById('score-error').hidden]`), [null, false, '1', true]);
  await tab.key('Tab'); await tab.type('hello'); await tab.key('Enter', 2);
  assert.deepEqual(await tab.read('sent.at(-1)'), ['other', null, 'hello']);
  await tab.close();
});

test('a form of the page\'s own, with its styles, sends and keeps what was not sent', { skip }, async () => {
  const tab = await page();
  await tab.read('own()');
  assert.equal(await tab.read('document.activeElement.id'), 'own-text', 'the first field has the focus');
  assert.deepEqual(await tab.read(`[getComputedStyle(document.getElementById('own')).color, getComputedStyle(document.getElementById('own')).fontFamily, at.querySelector('dialog').getAttribute('aria-label'), at.querySelector('dialog').matches(':modal')]`), ['rgb(1, 2, 3)', 'monospace', 'Send feedback', true]);
  await tab.read(`document.getElementById('own-send').click()`);
  assert.deepEqual(await tab.read('[problems, sent.length]'), [['message'], 0]);
  await tab.type('Half done');
  await tab.key('Escape'); await tab.until('!at');
  await tab.read('own()');
  assert.equal(await tab.read(`document.getElementById('own-text').value`), 'Half done');
  await tab.read(`document.getElementById('own-send').click()`);
  assert.deepEqual(await tab.read('[problems, sent]'), [[], [['problem', null, 'Half done']]]);
  assert.deepEqual(await tab.read('keys'), []);
  assert.deepEqual(tab.errors, []);
  await tab.close();
});

test('every option', { skip }, async () => {
  const tab = await page();
  await tab.read(`start({ kinds: ['idea', 'rating', 'other'], kind: 'other', message: 'hidden', texts: { title: '<b>Hallo</b>', send: 'Los', optional: '– freiwillig' } })`);
  assert.deepEqual(await tab.read(`[${FOCUS}, at.getElementById('title').textContent, at.querySelector('h2 b'), at.querySelector('.send').textContent, ${shown('textarea')}]`), ['other', '<b>Hallo</b>', null, 'Los', true]);
  await tab.read(click('[value=rating]')); assert.equal(await tab.read(shown('textarea')), false);
  await tab.read(click('[name=score][value="5"]')); await tab.read(click('.send'));
  assert.deepEqual(await tab.read('sent'), [['rating', 5, '']]);
  await tab.read('stop()');
  await tab.read(`start({ kinds: ['problem'], kind: 'idea', score: 'optional' })`);
  assert.equal(await tab.read(shown('[part=score]')), true);
  await tab.read('dwell.saves = false'); await tab.key('Tab'); await tab.type('x'); await tab.read(click('.send'));
  assert.deepEqual(await tab.read(`[at.getElementById('failure').textContent, sent.length, at.querySelector('textarea').value]`), ['This could not be saved. Try again.', 1, 'x']);
  await tab.close();
});

test('the draft, the counter, and a page without a connection', { skip }, async () => {
  const tab = await page();
  await tab.read(`start({ kind: 'idea', score: 'optional' })`);
  await tab.read(click('[name=score][value="2"]')); await tab.read(`at.querySelector('textarea').focus()`); await tab.type('half a thought'); await tab.key('Escape'); await tab.until('!at');
  assert.deepEqual(await tab.read(`[!!at, told]`), [false, ['closed']]);
  await tab.read(`start({ score: 'optional' })`);
  assert.deepEqual(await tab.read(`[at.querySelector('textarea').value, [...at.querySelectorAll(':checked')].map(e => e.value), ${shown('.clear')}]`), ['half a thought', ['idea', '2'], true]);

  const write = (n: number, letter = '😀') => tab.read(`(() => { const t = at.querySelector('textarea'); t.value = '${letter}'.repeat(${n}); t.dispatchEvent(new Event('input')); return at.querySelector('[part=count]').checkVisibility() && at.querySelector('[part=count]').textContent; })()`);
  assert.deepEqual([await write(4499), await write(4500), await write(4999), await write(5000), await write(5001)], [false, 'Letters left: 500', 'Letters left: 1', 'Letters left: 0', 'Letters too many: 1']);
  await tab.read(click('.send'));
  assert.deepEqual(await tab.read(`[at.getElementById('message-error').textContent, sent.length, ${FOCUS}]`), ['Letters too many: 1', 0, 'message']);
  await write(3, 'a'); await tab.offline(true); await tab.read(click('.send'));
  assert.match(await tab.read(`at.getElementById('sent').textContent`), /^You are offline/);
  await tab.read('stop()'); await tab.read('start()');
  assert.equal(await tab.read(`at.querySelector('textarea').value`), '', 'what was sent is no draft');
  await tab.close();
});

test('a second call, a press outside, and a page that takes the dialog away', { skip }, async () => {
  const tab = await page();
  await tab.read('start()'); await tab.read('start()');
  assert.equal(await tab.read(`document.querySelectorAll('dwell-feedback').length`), 1);
  await tab.press(720, 450); assert.equal(await tab.read('!!at'), true);
  await tab.press(5, 5); await tab.until('!at'); assert.deepEqual(await tab.read('[!!at, document.activeElement.id]'), [false, 'opener']);

  await tab.read('start()'); await tab.key('Tab'); await tab.type('kept');
  await tab.read(`document.querySelector('dwell-feedback').remove()`);
  await tab.read('told.length = 0; start()');
  assert.deepEqual(await tab.read(`[at.querySelector('dialog').open, at.querySelector('textarea').value, told]`), [true, 'kept', ['closed']]);
  await tab.read('stop(); stop()');
  assert.deepEqual(await tab.read('[!!at, told]'), [false, ['closed', 'closed']]);

  await tab.read('told.length = 0; start()');
  await tab.read(`document.body.prepend(document.querySelector('dwell-feedback'))`);
  assert.equal(await tab.read(`at.querySelector('dialog').matches(':modal')`), false);
  await tab.read('start()'); await new Promise(done => setTimeout(done, 100));
  assert.deepEqual(await tab.read(`[at.querySelector('dialog').matches(':modal'), document.querySelectorAll('dwell-feedback').length, at.querySelector('textarea').value, ${FOCUS}, told]`), [true, 1, 'kept', 'problem', []]);
  await tab.key('Escape'); await tab.until('!at'); assert.deepEqual(await tab.read('[!!at, document.activeElement.id, told]'), [false, 'opener', ['closed']]);
  await tab.close();
});

test('no style of the page makes a dialog that blocks it without being seen', { skip }, async () => {
  const tab = await page();
  const style = (text: string) => tab.read(`(() => { const s = new CSSStyleSheet(); s.replaceSync(${JSON.stringify(text)}); document.adoptedStyleSheets = [s]; })()`);
  for (const rule of [':not(:defined) { display: none }', 'body > :last-child { display: none !important }', 'dwell-feedback { visibility: hidden; opacity: 0; pointer-events: none; content-visibility: hidden }']) {
    await style(rule); await tab.read('start()');
    assert.deepEqual(await tab.read(`[at.querySelector('dialog').checkVisibility({ visibilityProperty: true }), at.querySelector('dialog').offsetWidth > 300, at.elementFromPoint(720, 450) !== null]`), [true, true, true], rule);
    if (pictures && rule.includes('opacity')) await tab.picture(`${pictures}/1440-hidden-by-the-page.png`);
    await tab.read('stop()');
  }
  await tab.read(`globalThis.errors = []; console.error = (...what) => errors.push(what.join(' ')); told.length = 0`);
  for (const rule of ['body { display: none }', 'dwell-feedback::part(dialog) { display: none }']) {
    await style(rule); await tab.read('start()');
    assert.deepEqual(await tab.read(`[!!at, told.splice(0), errors.splice(0).length]`), [false, ['closed'], 1], rule);
  }
  await style(''); await tab.read('start()');
  assert.equal(await tab.read(`at.querySelector('dialog').matches(':modal')`), true);
  await tab.close();
});

test('with forced colours every button can be seen', { skip }, async () => {
  const tab = await page(390, 844); await tab.media('light', 'active'); await tab.read('start()');
  assert.deepEqual(await tab.read(`['.send', '.close', '.row label'].map(b => getComputedStyle(at.querySelector(b)).border.split(' ').slice(0, 2).join(' '))`), ['1px solid', '1px solid', '1px solid']);
  if (pictures) await tab.picture(`${pictures}/390-forced-colours.png`);
  await tab.close();
});

/** What a person would see as broken: something sticks out, or a word is cut into letters. */
const BROKEN = `(() => {
  const dialog = at.querySelector('dialog'), box = dialog.getBoundingClientRect(), wrong = [];
  if (dialog.scrollWidth > dialog.clientWidth || document.documentElement.scrollWidth > innerWidth) wrong.push('scrolls sideways');
  if (box.left < 0 || box.right > innerWidth || box.top < 0 || box.bottom > innerHeight) wrong.push('dialog outside the page');
  for (const e of at.querySelectorAll('dialog *')) {
    if (!e.checkVisibility() || e.closest('svg')) continue;
    const r = e.getBoundingClientRect();
    if (r.left < box.left - 1 || r.right > box.right + 1) wrong.push('outside: ' + (e.className || e.tagName));
    if (e.scrollWidth > e.clientWidth + 1 && e.clientWidth && e.tagName !== 'INPUT') wrong.push('cut off: ' + e.textContent.slice(0, 40));
    if (e.matches('button, .row label') && (r.width < 44 || r.height < 44)) wrong.push('small: ' + e.textContent);
    const text = [...e.childNodes].find(n => n.nodeType === 3 && n.data.trim());
    if (text) for (const word of text.data.matchAll(/\\p{L}+/gu)) { if (word[0].length > 13) continue; // some do not fit in any way
      const range = document.createRange(); range.setStart(text, word.index); range.setEnd(text, word.index + word[0].length); if (new Set([...range.getClientRects()].map(r => Math.round(r.top))).size > 1) wrong.push('broken word: ' + word[0]); }
  }
  return wrong;
})()`;

test('fits at 390 and 1440 pixels, with text twice as large, with long words, in light and dark', { skip, timeout: 40_000 }, async () => {
  for (const [name, browser] of [['usual', usual], ['large', large]] as const) for (const width of [390, 1440]) {
    const tab = await page(width, width === 390 ? 844 : 900, browser);
    for (const german of [false, true]) {
      await tab.read(`start({ kinds: ['problem', 'idea', 'rating', 'other'], kind: 'idea', score: 'optional', texts: ${german ? 'GERMAN' : '{}'} })`);
      await tab.read(click('[name=score][value="4"]'));
      const what = `${width}-${name}-${german ? 'german' : 'english'}`;
      if (german && pictures) await tab.picture(`${pictures}/${what}-first.png`);
      assert.deepEqual(await tab.read(BROKEN), [], what);
      assert.equal(await tab.read(`getComputedStyle(at.querySelector('textarea')).fontSize`), name === 'usual' ? '16px' : '32px');
      for (const scheme of ['light', 'dark'] as const) if (pictures) { await tab.media(scheme); await tab.picture(`${pictures}/${what}-${scheme}.png`); }
      await tab.media('light');
      if (german && pictures) { await tab.read(`at.querySelector('dialog').scrollTop = 1e6`); await tab.picture(`${pictures}/${what}-end.png`); }
      if (!german) {
        await tab.read(click('.clear')); await tab.read(click('[value=rating]')); await tab.read(click('.send'));
        assert.deepEqual(await tab.read(BROKEN), [], `${what} with a mistake`);
        await tab.key(' ');
        if (pictures) await tab.picture(`${pictures}/${what}-focus.png`);
        await tab.read(click('.send')); assert.deepEqual(await tab.read(BROKEN), [], `${what} sent`);
        if (pictures) await tab.picture(`${pictures}/${what}-sent.png`);
      }
      await tab.read('stop()');
    }
    await tab.close();
  }
});

test('the look of the page stays outside, what the app chose comes in', { skip }, async () => {
  const tab = await page(390, 844);
  const look = () => tab.read(`(() => { const s = getComputedStyle(at.querySelector('.send')), t = getComputedStyle(at.querySelector('.hint')); return [s.fontSize, s.textTransform, s.letterSpacing, s.lineHeight, s.fontStyle, t.textAlign, t.wordBreak, s.color, at.querySelector('dialog').offsetHeight]; })()`);
  await tab.read('start()'); const plain = await look(); await tab.read('stop()');
  await tab.read(`document.documentElement.classList.add('loud')`); await tab.read('start()');
  assert.deepEqual(await look(), plain); assert.deepEqual(await tab.read(BROKEN), []);
  await tab.read(`(() => { const s = document.querySelector('dwell-feedback').style; s.setProperty('--dwell-accent', 'rgb(0, 100, 0)'); s.setProperty('--dwell-font', 'serif'); s.setProperty('color-scheme', 'dark'); })()`);
  assert.deepEqual(await tab.read(`(() => { const s = getComputedStyle(at.querySelector('.send')); return [s.backgroundColor, s.fontFamily, s.fontSize, getComputedStyle(at.querySelector('dialog')).backgroundColor]; })()`), ['rgb(0, 100, 0)', 'serif', '16px', 'rgb(29, 30, 34)']);
  await tab.close();
});
