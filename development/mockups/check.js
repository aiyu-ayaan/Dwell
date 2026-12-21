// Loads every page in a frame, in all apps and in one app, and checks numbers, layout, contrast, words and behaviour.
// Open check.html in a browser. The result is also in the title of the page.
const out = [], ok = (name, pass, info = '') => out.push(`${pass ? 'ok  ' : 'FAIL'} ${name} ${pass ? '' : info}`);
const wait = ms => new Promise(r => setTimeout(r, ms));
const lum = c => { const [r, g, b] = c.map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const rgb = s => (s.match(/[\d.]+/g) || []).map(Number);
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
const num = s => +s.replace(/,/g, '');
// Words that people without a technical job may not know. Small developer names (.dev) and code are left out.
const HARD = /\b(median|retention|stickiness|funnels?|cohorts?|percentile|sessions?|events?|platforms?|config|JSON|CSV|API|database|keys?|parse|IDs?|IP|SDK|library|boolean|string|null|undefined|NaN)\b/i;
function audit(d, name) {
  const win = d.defaultView, seen = e => { const r = e.getBoundingClientRect(); return r.width && r.height && win.getComputedStyle(e).visibility !== 'hidden'; };
  ok(`${name}: no sideways scroll`, d.documentElement.scrollWidth <= win.innerWidth, d.documentElement.scrollWidth);
  const bad = new Set(), small = new Set(), words = new Set();
  for (const e of d.querySelectorAll('body *')) {
    if (e.closest('script, svg') || !seen(e)) continue;
    if (!e.closest('.dev, code, .code, .more, [data-credit]') && [...e.childNodes].some(n => n.nodeType === 3 && HARD.test(n.data))) words.add(e.textContent.trim().slice(0, 50));
    if (e.closest('.sr, :disabled, [aria-hidden=true]')) continue;
    if ([...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) {
      let p = e, bg; while (p && !(bg = rgb(win.getComputedStyle(p).backgroundColor), bg.length === 3 || bg[3] > .99)) p = p.parentElement;
      const c = ratio(rgb(win.getComputedStyle(e).color).slice(0, 3), (bg || [29, 30, 34]).slice(0, 3));
      if (c < 4.5) bad.add(`${e.className || e.tagName} "${e.textContent.trim().slice(0, 20)}" ${c.toFixed(2)}`);
    }
    if (e.matches('button, a, select, input, summary') && !e.matches('.days button, p a, li a, footer a, .skip, input[type=checkbox], input[type=radio]')) { const r = e.getBoundingClientRect(); if (r.height < 24 || r.width < 24) small.add(`${e.id || e.textContent.trim().slice(0, 20)} ${r.width | 0}x${r.height | 0}`); }
    if (e.matches('button, select, input') && !(e.getAttribute('aria-label') || e.textContent.trim() || e.labels?.length)) small.add('no name: ' + e.outerHTML.slice(0, 60));
  }
  ok(`${name}: text contrast 4.5`, !bad.size, [...bad].join(' | ')); ok(`${name}: controls named and 24 px`, !small.size, [...small].join(' | ')); ok(`${name}: everyday words`, !words.size, [...words].join(' | '));
}
// Invented numbers still have to agree with each other.
function numbers() {
  for (const app of ['all', ...LIVE.map(a => a.id)]) for (const p of ['all', ...(app === 'all' ? Object.keys(P) : appOf(app).p)]) {
    const n = people(app, p), c = countriesOf(app, p); ok(`numbers ${app} ${p}: countries add up`, add(Object.values(c)) === n && Object.values(c).every(v => v >= 0), JSON.stringify(c));
    for (const [code, v] of Object.entries(c)) if (code) { const x = citiesOf(code, v); if (x.rest < 0 || x.named.some(y => y.n < SMALL)) ok(`numbers ${app} ${p} ${code}: cities`, false, JSON.stringify(x)); }
    if (app === 'all') { const parts = LIVE.filter(a => p === 'all' || a.p.includes(p)).map(a => [people(a.id, p), countriesOf(a.id, p)]); ok(`numbers all ${p}: merged people between biggest app and sum`, n >= Math.max(...parts.map(x => x[0])) && n <= add(parts.map(x => x[0])));
      ok(`numbers all ${p}: the same in every country`, Object.keys(c).filter(Boolean).every(k => c[k] >= Math.max(...parts.map(x => x[1][k] || 0)) && c[k] <= add(parts.map(x => x[1][k] || 0)))); }
  }
  ok('numbers: apps add up to all people', having(APPMIX, 'all') === people('all') && LIVE.every(a => having(APPMIX, a.id) === people(a.id)));
  for (const app of Object.keys(MOVES)) for (const [a, b] of [['web', 'desktop'], ['web', 'android'], ['desktop', 'android']]) { const both = add(Object.entries(MIX[app]).filter(([k]) => k.includes(a) && k.includes(b)).map(([, n]) => n)); ok(`numbers ${app}: ${a} and ${b} moves`, both === add(MOVES[app].filter(m => m.includes(a) && m.includes(b)).map(m => m[2])), both); }
  for (const [a, b] of [['fieldnote', 'scan'], ['fieldnote', 'boards'], ['scan', 'boards']]) ok(`numbers: ${a} and ${b} moves`, add(Object.entries(APPMIX).filter(([k]) => k.includes(a) && k.includes(b)).map(([, n]) => n)) === add(APPMOVES.filter(m => m.includes(a) && m.includes(b)).map(m => m[2])));
  for (const [app, v] of Object.entries(VERSIONS)) for (const [p, list] of Object.entries(v)) ok(`numbers ${app} ${p}: versions make 100%`, add(list.map(x => x[1])) === 100);
  for (const c of new Set(Object.values(COUNTRIES).flatMap(Object.keys))) ok(`map: ${c} has a name`, countryName(c) !== c);
  // The simple map leaves out very small countries. They must be in the list, and only these may be missing.
  ok('map: only small countries are missing', [...new Set(Object.values(COUNTRIES).flatMap(Object.keys))].filter(c => !WORLD[c]).sort().join() === 'MT,MU,SG', [...new Set(Object.values(COUNTRIES).flatMap(Object.keys))].filter(c => !WORLD[c]).join());
  for (const [c, d] of Object.entries(WORLD)) for (const ring of d.split('Z').filter(Boolean)) { const xs = ring.slice(1).split('L').map(p => +p.split(',')[0]); if (xs.some((x, i) => i && Math.abs(x - xs[i - 1]) > 300)) ok(`map: ${c} has no line across the map`, false); }
  ok('map: Russia ends where it should', Math.max(...WORLD.RU.match(/-?[\d.]+,/g).map(parseFloat)) < 940, WORLD.RU.length);
}
// Every page is opened in its own frame. Four run at the same time.
async function visit(file, app, w) {
  const f = document.createElement('iframe'); f.style = `width:${w}px;height:900px;border:0`; f.src = `${file}.html?app=${app}&fresh=${Math.random()}`; // never an old copy
  document.body.append(f); const errors = [];
  await new Promise(r => (f.onload = r)); f.contentWindow.onerror = m => errors.push(m); await wait(250);
  const d = f.contentDocument, $ = s => d.querySelector(s), $$ = s => [...d.querySelectorAll(s)], n = `${file} ${app} ${w}`, set = (e, v) => { e.value = v; e.dispatchEvent(new Event(e.type === 'range' || e.type === 'search' || e.type === 'text' ? 'input' : 'change', { bubbles: true })); };
  const press = p => $(`[data-p=${p}]`).click(), text = s => $(s).textContent;
  ok(`${n}: drew the page`, $('h1') && !$('[data-ready]').hidden && $('main').innerText.length > 200); audit(d, n);
  if (app === 'fieldnote') {
    for (const s of ['loading', 'empty', 'error', 'late', 'offline']) { set($('#state'), s); await wait(30); ok(`${n} ${s}: shows something`, $('main').innerText.length > 30); if (s !== 'loading') audit(d, `${n} ${s}`); }
    set($('#state'), 'error'); $('[data-retry]').click(); await wait(900); ok(`${n}: try again brings data back`, !$('[data-ready]').hidden);
  }
  if (w === 390) { $('.bar [data-menu]').click(); ok(`${n}: menu opens and takes focus`, $('.side').classList.contains('open-menu') && $('.side').contains(d.activeElement)); audit(d, n + ' menu'); d.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); ok(`${n}: Escape closes it`, !$('.side').classList.contains('open-menu')); }
  $('.switch').open = true; ok(`${n}: switcher lists all apps and Add app`, $$('.drop li').length === 1 + APPS.length && !!$('.addapp')); audit(d, n + ' switcher'); $('.switch').open = false;
  for (const t of $$('.tabs [role=tab]')) { t.click(); await wait(20); audit(d, `${n} ${t.textContent}`); }
  if (file === 'index') {
    const total = num(text('#hero')); ok(`${n}: people`, total === people(app), total); ok(`${n}: rows add up to the total`, add($$('.mix b').map(e => num(e.textContent))) === total);
    ok(`${n}: chart lines`, $$('#active svg path[fill=none]').length === 4, $$('#active svg path[fill=none]').length); press('android'); ok(`${n}: Android only`, num(text('#hero')) === people(app, 'android')); press('all');
    $('#active').focus(); $('#active').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' })); ok(`${n}: chart reads by keyboard`, !!$('#active .tip')); $('#t1').click(); ok(`${n}: table form`, $$('#activetable tbody tr').length === 30 && $('#active').hidden); audit(d, n + ' table');
    if (app === 'all') { ok(`${n}: a row for each app`, $$('#apps tbody tr').length === APPS.length); $('[data-by=platform]').click(); ok(`${n}: chart by device`, /Web/.test(text('#legend')) && !/Scan/.test(text('#legend'))); }
  }
  if (file === 'index') { set($('#state'), 'ready'); const a = text('#feed'); await wait(3300); ok(`${n}: live lines arrive`, text('#feed') !== a || d.hidden); $('#pause').click(); const b = text('#feed'); await wait(3300); ok(`${n}: pause stops them`, text('#feed') === b); $('#pause').click(); set($('#state'), 'offline'); const c = text('#feed'); await wait(3300); ok(`${n}: nothing pretends to be live without a connection`, text('#feed') === c && /Not live/.test(text('#live'))); set($('#state'), 'ready'); }
  if (file === 'places') {
    const list = () => add($$('.countries b').map(e => num(e.textContent))); ok(`${n}: list adds up`, list() === people(app), list()); press('android'); ok(`${n}: Android only`, list() === people(app, 'android')); press('all');
    ok(`${n}: lit countries are the listed ones`, $$('#map .some').length === Object.entries(countriesOf(app)).filter(([c, v]) => c && v && WORLD[c]).length); $('[data-open=IN]').click(); ok(`${n}: cities add up`, add($$('#places .mix b').map(e => num(e.textContent))) === countriesOf(app).IN && $('#map .open').dataset.c === 'IN'); audit(d, n + ' cities'); $('#back').click(); ok(`${n}: back returns focus`, d.activeElement.dataset.open === 'IN');
  }
  if (file === 'analytics') { press('android'); $('[data-tab=events]').click(); ok(`${n}: Android only`, !/board/i.test(text('#events'))); press('all'); }
  if (file === 'users') { set($('#q'), 'anna'); ok(`${n}: search`, $$('#list tbody tr').length === 1); set($('#q'), 'zzz'); ok(`${n}: nobody matches`, !$('#none').hidden); set($('#q'), ''); press('android'); ok(`${n}: Android only`, $$('#list tbody tr').every(r => r.querySelector('.picons .android'))); press('all'); }
  if (file === 'user') {
    press('android'); ok(`${n}: Android only`, !$('#events .web, #events .desktop') && !!$('#events .android')); press('all'); $('[data-day="22"]').click(); ok(`${n}: a day filters`, $$('#events li').length === 2); set($('#which'), ''); ok(`${n}: all days again`, $$('#events li').length > 10);
    $('[data-delete]').click(); ok(`${n}: delete needs the number`, $('#del').open && $('#really').disabled); set($('#confirm'), 'u_48213'); ok(`${n}: delete unlocks`, !$('#really').disabled); audit(d, n + ' dialog'); $('#del').close('cancel');
  }
  if (file === 'config' && app === 'fieldnote') {
    set($('[data-pct]'), 80); ok(`${n}: slider previews`, text('#gets').includes('On for 80%') && !$('#save').hidden); audit(d, n + ' unsaved'); $('#publish').click(); ok(`${n}: publish is recorded`, text('#hist').includes('50% to 80%') && $('#save').hidden); $('.toast button').click(); ok(`${n}: undo`, $('[data-pct]').value === '50');
    $('#kill').click(); audit(d, n + ' switch off'); $('#kd').close('off'); await wait(50); ok(`${n}: off for everyone`, !text('#gets').includes('On') && !$('#killed').hidden); audit(d, n + ' off'); $('#again').click(); ok(`${n}: on again`, text('#gets').includes('On for 50%'));
    $('#copy').click(); audit(d, n + ' copy'); $('#target').value = 'boards'; $('#cd').close('copy'); await wait(50); const saved = JSON.parse(localStorage.getItem('dwell-mockup-2')).keys; ok(`${n}: a copy stays separate and drops Android`, saved.boards.some(k => k.k === 'pdf_export') && !JSON.stringify(saved.boards.find(k => k.k === 'pdf_export').rules).includes('android'));
    $('[data-new]').click(); $('#nf').requestSubmit(); ok(`${n}: a new control needs a name`, !!text('#ne')); set($('#nk'), 'Export to PDF!'); $('#nk').value = 'pdf export'; $('#nf').requestSubmit(); ok(`${n}: no two controls with one name`, /already/.test(text('#ne'))); audit(d, n + ' new'); $('#nd').close();
  }
  if (file === 'config' && app === 'all') { const own = $$('[data-key] a.cell').length; ok(`${n}: every value belongs to one app`, own === f.contentWindow.eval('add(APPS.map(a => keysOf(a.id).length))'), own); }
  if (file === 'add') { $('#new').requestSubmit(); ok(`${n}: needs a name`, !!text('#nameerr')); $('#name').value = 'Scan'; $('#new').requestSubmit(); ok(`${n}: names are unique`, /already/.test(text('#nameerr'))); audit(d, n + ' errors'); }
  ok(`${n}: no script errors`, !errors.length, errors.join()); f.remove();
}
async function adding() {
  const f = document.createElement('iframe'); f.style = 'width:1440px;height:900px;border:0'; f.src = 'add.html?app=all'; document.body.append(f); const load = () => new Promise(r => (f.onload = r)); await load(); await wait(200);
  let d = f.contentDocument; d.querySelector('#name').value = '<b>Kids</b>'; d.querySelector('[name=p][value=android]').click(); d.querySelector('#copy').value = 'fieldnote'; let next = load(); d.querySelector('#new').requestSubmit(); await next; await wait(200);
  d = f.contentDocument; const id = JSON.parse(localStorage.getItem('dwell-mockup-2')).apps.at(-1).id; ok('add: the new app is chosen, its name is only text', d.querySelector('.switch strong').textContent === '<b>Kids</b>' && !d.querySelector('.switch strong b')); audit(d, 'add: setup');
  for (const page of ['index', 'places', 'analytics', 'platforms', 'users']) { next = load(); f.src = `${page}.html?app=${id}`; await next; await wait(150); d = f.contentDocument; ok(`add: ${page} says there is no data yet`, d.querySelector('[data-ready]').hidden && /no data yet/.test(d.querySelector('main').innerText)); }
  next = load(); f.src = `config.html?app=${id}`; await next; await wait(150); d = f.contentDocument; ok('add: copied controls, Android only', d.querySelectorAll('#keys li').length === KEYS.fieldnote.length && !d.querySelector('#gets .web')); audit(d, 'add: controls'); f.remove();
}
(async () => {
  const before = localStorage.getItem('dwell-mockup-2'), t = performance.now(); // your own test apps come back at the end
  const run = async list => { const q = [...list]; await Promise.all([1, 2, 3, 4].map(async () => { while (q.length) { const job = q.shift(); try { await visit(...job); } catch (e) { ok(job.join(' '), false, e.stack); } } })); };
  localStorage.removeItem('dwell-mockup-2'); delete store.keys; delete store.apps; // always the same start, also after a run that was cut off
  try {
    numbers(); const pages = ['index', 'analytics', 'platforms', 'places', 'users', 'config', 'user', 'add'];
    await run([1440, 390].flatMap(w => ['all', 'fieldnote'].flatMap(app => pages.filter(p => !(app === 'all' && p === 'user')).map(p => [p, app, w])))); await adding();
  } catch (e) { ok('the checks finished', false, e.stack); }
  before === null ? localStorage.removeItem('dwell-mockup-2') : localStorage.setItem('dwell-mockup-2', before);
  document.querySelector('pre').textContent = out.join('\n'); window.result = out; window.took = (performance.now() - t) / 1000; document.title = `${out.filter(l => l.startsWith('FAIL')).length} of ${out.length} failed`;
})();
