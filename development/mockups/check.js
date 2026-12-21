// Loads each screen in a frame and checks layout, contrast and behaviour. Open check.html in a browser.
const out = [], ok = (name, pass, info = '') => out.push(`${pass ? 'ok  ' : 'FAIL'} ${name} ${pass ? '' : info}`);
const wait = ms => new Promise(r => setTimeout(r, ms));
const lum = c => { const [r, g, b] = c.map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const rgb = s => (s.match(/[\d.]+/g) || []).map(Number);
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
function audit(d, w, name) {
  const win = d.defaultView, seen = e => { const r = e.getBoundingClientRect(); return r.width && r.height && win.getComputedStyle(e).visibility !== 'hidden'; };
  ok(`${name}: no sideways scroll`, d.documentElement.scrollWidth <= win.innerWidth, d.documentElement.scrollWidth);
  const bad = new Set(), small = new Set();
  for (const e of d.querySelectorAll('body *')) {
    if (!seen(e) || e.closest('.sr, script, :disabled, [aria-hidden=true]')) continue;
    if ([...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) {
      let p = e, bg; while (p && !(bg = rgb(win.getComputedStyle(p).backgroundColor), bg.length === 3 || bg[3] > .99)) p = p.parentElement;
      const c = ratio(rgb(win.getComputedStyle(e).color).slice(0, 3), (bg || [29, 30, 34]).slice(0, 3));
      if (c < 4.5) bad.add(`${e.className || e.tagName} "${e.textContent.trim().slice(0, 20)}" ${c.toFixed(2)}`);
    }
    if (e.matches('button, a, select, input, summary') && !e.matches('.days button, p a, li a, .skip')) { const r = e.getBoundingClientRect(); if (r.height < 24 || r.width < 24) small.add(`${e.id || e.textContent.trim().slice(0, 20)} ${r.width | 0}x${r.height | 0}`); }
    if (e.matches('button, select, input') && !(e.getAttribute('aria-label') || e.textContent.trim() || e.labels?.length)) small.add('no name: ' + e.outerHTML.slice(0, 60));
  }
  ok(`${name}: text contrast 4.5`, !bad.size, [...bad].join(' | ')); ok(`${name}: controls named and 24 px`, !small.size, [...small].join(' | '));
}
(async () => {
  for (const w of [1440, 390]) for (const p of ['index', 'user', 'config']) {
    const f = document.createElement('iframe'); f.style = `width:${w}px;height:900px;border:0`; f.src = p + '.html'; document.body.append(f); const errors = [];
    await new Promise(r => (f.onload = r)); f.contentWindow.onerror = m => errors.push(m); await wait(250);
    const d = f.contentDocument, $ = s => d.querySelector(s), n = `${p} ${w}`, fire = (e, v) => { e.value = v; e.dispatchEvent(new Event(e.type === 'range' ? 'input' : 'change', { bubbles: true })); };
    audit(d, w, n);
    for (const s of ['loading', 'empty', 'error', 'late']) { fire($('#state'), s); await wait(30); ok(`${n} ${s}: shows something`, $('main').innerText.length > 30); if (s !== 'loading') audit(d, w, `${n} ${s}`); }
    $('#state').value = 'error'; fire($('#state'), 'error'); $('[data-retry]').click(); await wait(900); ok(`${n}: try again brings data back`, !$('[data-ready]').hidden);
    if (w === 390) { $('.bar [data-menu]').click(); ok(`${n}: menu opens and takes focus`, $('.side').classList.contains('open-menu') && $('.side').contains(d.activeElement)); audit(d, w, n + ' menu'); d.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); ok(`${n}: Escape closes it`, !$('.side').classList.contains('open-menu')); }
    $('[data-p=android]').click(); await wait(50);
    if (p === 'index') {
      ok(`${n}: Android filter`, $('#hero').textContent === '2,129' && [...d.querySelectorAll('#mix li')].filter(e => e.offsetParent).length === 4); $('[data-p=all]').click();
      const rows = [...d.querySelectorAll('#mix b')].reduce((a, b) => a + +b.textContent.replace(',', ''), 0); ok(`${n}: overlap adds up to the total`, fmtNum($('#hero').textContent) === rows, rows);
      $('#active').focus(); $('#active').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' })); ok(`${n}: chart reads by keyboard`, !!$('.tip')); $('#t1').click(); ok(`${n}: table form`, d.querySelectorAll('#activetable tbody tr').length === 30 && !$('#activetable').hidden && $('#active').hidden); audit(d, w, n + ' table');
    }
    if (p === 'user') {
      ok(`${n}: Android filter`, !d.querySelector('#events .web, #events .desktop') && !!$('#events .android')); $('[data-p=all]').click();
      $('[data-day="22"]').click(); ok(`${n}: a day filters events`, d.querySelectorAll('#events li').length === 2 && $('#which').value === '22'); fire($('#which'), ''); ok(`${n}: all days again`, d.querySelectorAll('#events li').length > 10);
      const days = [...d.querySelectorAll('.lane')].map(l => [...l.querySelectorAll('button')].map(b => !!b.querySelector('i'))); f.contentWindow.eval('events').forEach(([i, , q, name]) => ok(`${n}: ${name} on day ${i} has use`, days[['web', 'desktop', 'android'].indexOf(q)][i]));
      $('[data-delete]').click(); ok(`${n}: delete needs the ID`, $('#del').open && $('#really').disabled); $('#confirm').value = 'u_48213'; $('#confirm').dispatchEvent(new Event('input')); ok(`${n}: delete unlocks`, !$('#really').disabled); audit(d, w, n + ' dialog'); $('#del').close('cancel'); $('#t2').click(); audit(d, w, n + ' table');
    }
    if (p === 'config') {
      $('[data-p=all]').click(); fire($('#pct'), 80); ok(`${n}: slider previews`, $('#gets').textContent.includes('On 80%') && !$('#save').hidden); audit(d, w, n + ' unsaved');
      $('#publish').click(); ok(`${n}: publish is recorded`, $('#hist').textContent.includes('50% to 80%') && $('#save').hidden); $('.toast button').click(); ok(`${n}: undo`, $('#pct').value === '50');
      $('#kill').click(); $('#kd').close('off'); await wait(50); ok(`${n}: off for everyone`, !$('#gets').textContent.includes('On') && !$('#killed').hidden); audit(d, w, n + ' off'); $('#again').click(); ok(`${n}: on again`, $('#gets').textContent.includes('On 50%'));
    }
    ok(`${n}: no script errors`, !errors.length, errors.join()); f.remove();
  }
  document.querySelector('pre').textContent = out.join('\n'); window.result = out; document.title = `${out.filter(l => l.startsWith('FAIL')).length} of ${out.length} failed`;
})();
const fmtNum = s => +s.replace(',', '');
