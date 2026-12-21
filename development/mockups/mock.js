// Shared frame and charts of the mockups. Load data.js after this file.
const P = { web: 'Web', desktop: 'Desktop', android: 'Android' };
const PATHS = {
  web: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  desktop: '<rect x="3" y="4" width="18" height="12" rx="1.5"/><path d="M8 20h8M12 16v4"/>',
  android: '<rect x="6.5" y="2.5" width="11" height="19" rx="2"/><path d="M11 18.5h2"/>',
  overview: '<path d="M4 19V9M10 19V5M16 19v-7M21 19H3"/>', analytics: '<path d="M3 17l6-6 4 4 8-9"/>',
  platforms: '<path d="M4 6h16M4 12h10M4 18h13"/>', users: '<circle cx="12" cy="8" r="4"/><path d="M4 21c1-5 4-7 8-7s7 2 8 7"/>',
  config: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  feedback: '<path d="M4 5h16v11H10l-5 4v-4H4z"/>', campaigns: '<path d="M6 17V11a6 6 0 0112 0v6l2 1H4zM10 21h4"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l5 5"/>', store: '<path d="M4 9l2-5h12l2 5M4 9h16v11H4zM10 20v-6h4v6"/>',
  connections: '<path d="M9 7V3M15 7V3M6 7h12v4a6 6 0 01-12 0zM12 17v4"/>', settings: '<circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1"/>',
  warn: '<path d="M12 4l9 16H3zM12 10v4M12 17v.2"/>', check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>', off: '<circle cx="12" cy="12" r="8.5"/><path d="M6 18L18 6"/>',
  places: '<path d="M12 21c5-5.5 7-8.5 7-11.5a7 7 0 10-14 0C5 12.5 7 15.5 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>',
  apps: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>', plus: '<path d="M12 5v14M5 12h14"/>',
  updown: '<path d="M8 9l4-4 4 4M8 15l4 4 4-4"/>', next: '<path d="M9 5l7 7-7 7"/>', menu: '<path d="M4 7h16M4 12h16M4 17h16"/>', close: '<path d="M6 6l12 12M18 6L6 18"/>',
};
const icon = (n, cls = '') => `<svg class="icon ${cls}" viewBox="0 0 24 24" aria-hidden="true">${PATHS[n]}</svg>`;
const plat = (p, text = P[p]) => `<span class="plat ${p}">${icon(p)}${text}</span>`;
const $ = (s, el = document) => el.querySelector(s), $$ = (s, el = document) => [...el.querySelectorAll(s)];
const fmt = n => Math.round(n).toLocaleString('en');
const day = i => new Date(Date.UTC(2026, 10, 22 + i)); // 30 days, 22 November to 21 December 2026
const dayName = (i, o = { day: 'numeric', month: 'short' }) => day(i).toLocaleDateString('en-GB', { timeZone: 'UTC', ...o });

function toast(text, undo) {
  const t = $('.toast'); t.textContent = text;
  if (undo) { const b = document.createElement('button'); b.textContent = 'Undo'; b.onclick = () => { t.textContent = ''; undo(); }; t.append(b); }
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.textContent = ''), undo ? 8000 : 4000);
}

// Builds a page: head, cards, and the frame around them.
// o: { nav, title, lead, actions, body, empty, error, crumbs, always, plain } always: also useful before an app has data. plain: no platform or date filter.
function page(o) {
  document.title = `${o.title}, Dwell mockup`;
  $('main').innerHTML = `<div class="head"><div><h1>${o.title}</h1>${o.lead ? `<p class="soft">${o.lead}</p>` : ''}</div><div class="actions">${o.actions || ''}</div></div><div data-ready class="stack">${o.body}</div>`;
  frame(o.nav, { empty: o.empty || ['Nothing here yet', 'There is no data in these dates.', 'Show the last 90 days'], error: o.error || ['The numbers did not load', 'Nothing is lost. Dwell is still saving what people do, and the numbers come back later.'], always: o.always, plain: o.plain }, o.crumbs || [o.title]);
}
const card = (title, sub, body, o = {}) => `<section class="card" ${o.attr || ''}><header><div><h2>${title}</h2>${sub ? `<p>${sub}</p>` : ''}</div>${o.side || ''}</header><div class="in">${body}</div>${o.foot ? `<footer>${o.foot}</footer>` : ''}</section>`;
// head: names, a leading > aligns right. rows: [cells, attributes].
const table = (head, rows) => `<div class="scroll"><table><thead><tr>${head.map(h => `<th ${h[0] === '>' ? 'class="r"' : ''}>${h.replace(/^>/, '')}</th>`).join('')}</tr></thead><tbody>${rows.map(([c, attr = '']) => `<tr ${attr}>${c.map((x, i) => `<td ${head[i][0] === '>' ? 'class="r"' : ''}>${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
const deltaTag = d => `<span class="delta ${d > 0 ? 'up' : d < 0 ? 'down' : ''}">${d > 0 ? '+' : d < 0 ? '−' : ''}${Math.abs(d)}%</span>`;
const platIcons = ps => `<span class="picons">${ps.map(p => `<span class="${p}">${icon(p)}<span class="sr">${P[p]} </span></span>`).join('')}</span>`;
// Lighter means more. Grey, because each colour already means a platform or an app.
const heat = v => { const t = Math.min(1, v / 55), c = [40, 42, 48].map((a, i) => Math.round(a + ([214, 216, 222][i] - a) * t ** 1.3)); return `background:rgb(${c});color:${c[0] > 117 ? '#000' : '#fff'}`; };
const heatGrid = (cols, rows, none = 'Not yet') => `<div class="heatgrid" style="--n:${cols.length}"><span></span>${cols.map(d => `<span class="colh">${d}</span>`).join('')}${rows.map(([name, ...v]) => `<span>${name}</span>` + v.map(x => x === null ? `<span class="heat none">${none}</span>` : `<span class="heat" style="${heat(x)}">${x}%</span>`).join('')).join('')}</div>`;
// Rows with a bar behind the name: [name, number, share in percent].
const bars = rows => `<ul class="mix plain">${rows.map(([name, n, pct]) => `<li><span class="fill" style="width:${pct}%"></span><span>${name}</span><b>${fmt(n)}</b><span>${Math.round(pct)}%</span></li>`).join('')}</ul>`;
// The filter buttons change what `draw` shows. Runs once at the start.
const onPlatform = draw => { document.addEventListener('platform', e => draw(e.detail)); draw('all'); };
const spans = (time, where = 'all') => `<div class="span">${Object.entries(time).filter(([p]) => where === 'all' || p === where).map(([p, [md, a, x]]) => `<div class="${p}"><div class="top">${plat(p)}<b>${mins(md)}</b></div><div class="track" aria-hidden="true"><span class="reach" style="width:${x / 1.4}%"></span><span class="mid" style="left:${md / 1.4}%"></span></div><div class="meta"><span>9 of 10 people stay below ${mins(x)}</span></div></div>`).join('')}</div>`;
// Which things one person uses: exact sets that add up. kinds: [{ id, name, icon }].
function overlap(parts, kinds, platforms) {
  const total = add(Object.values(parts)), top = Math.max(...Object.values(parts));
  return `<ul class="mix" style="--k:${kinds.length}">` + Object.entries(parts).sort((a, b) => b[1] - a[1]).map(([k, n]) => { const on = kinds.filter(x => k.split(' ').includes(x.id)), name = on.length === kinds.length && on.length > 2 ? 'All three' : on.map(x => x.name).join(' and ') + (on.length === 1 && kinds.length > 1 ? ' only' : ''); return `<li ${platforms ? `data-has="${k}"` : ''}><span class="fill" style="width:${n / top * 100}%"></span><span class="cells" aria-hidden="true">${kinds.map(x => on.includes(x) ? `<span class="${x.id}">${x.icon}</span>` : '<i></i>').join('')}</span><span>${name}</span><b>${fmt(n)}</b><span>${Math.round(n / total * 100)}%</span></li>`; }).join('') + '</ul>';
}
// Tabs inside a page. The open tab is part of the address, so it can be shared.
function tabs(el, list) {
  const pick = (k, focus) => { $$('[role=tab]', el).forEach(b => { const on = b.dataset.tab === k; b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1; if (on && focus) b.focus(); }); list.forEach(([id]) => ($(`#tab-${id}`).hidden = id !== k)); history.replaceState(null, '', `${location.pathname}${location.search}#view-${k}`); dispatchEvent(new Event('resize')); };
  el.className = 'tabs'; el.setAttribute('role', 'tablist');
  el.innerHTML = list.map(([k, name]) => `<button role="tab" data-tab="${k}" aria-controls="tab-${k}">${name}</button>`).join('');
  $$('[role=tab]', el).forEach((b, i, bs) => { b.onclick = () => pick(b.dataset.tab); b.onkeydown = e => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) pick(bs[(i + d + bs.length) % bs.length].dataset.tab, true); }; });
  list.forEach(([k]) => $(`#tab-${k}`).setAttribute('role', 'tabpanel'));
  const want = location.hash.slice(6); // after "#view-" pick(list.some(([k]) => k === want) ? want : list[0][0]);
}

// Frame: navigation, app switcher, platform filter, dates and the switch between screen states.
function frame(page, states, crumbs) {
  const groups = [['overview', 'analytics', 'platforms', 'places', 'users'], ['config', 'feedback', 'campaigns'], ['search', 'store', 'connections'], ['settings']];
  const names = { analytics: 'Reports', platforms: 'Devices', places: 'Places', users: 'People', config: 'Controls', campaigns: 'Messages', search: 'Website visitors', store: 'App store', connections: 'Connected services' };
  const later = ['feedback', 'campaigns', 'search', 'store', 'connections', 'settings']; // not designed yet
  const label = k => names[k] || k[0].toUpperCase() + k.slice(1), file = k => k === 'overview' ? 'index' : k; // file names
  const app = $('.app'), main = $('main'), broken = SERVICES.some(s => s.stopped && inScope(s.app)) && !store.fixed, news = here?.isNew ? 0 : { all: 21, fieldnote: 12, scan: 6, boards: 3 }[scope];
  const base = location.pathname.endsWith('/user.html') ? 'users.html' : location.pathname.endsWith('/add.html') ? 'index.html' : '';
  const choice = (id, m, name, sub) => `<li><a href="${base}?app=${id}" ${id === scope ? 'aria-current="true"' : ''}>${m}<span><strong>${name}</strong><small>${sub}</small></span>${id === scope ? icon('check') : ''}</a></li>`;
  const allMark = `<span class="appmark every" aria-hidden="true">${icon('apps')}</span>`, about = a => a.isNew ? 'Not connected yet' : `${fmt(people(a.id))} people`;
  app.insertAdjacentHTML('beforebegin', '<a class="skip" href="#main">Skip to content</a>');
  app.insertAdjacentHTML('afterbegin', `<aside class="side" id="side"><button class="button menu" data-menu aria-label="Close menu">${icon('close')}</button>
    <details class="switch"><summary aria-label="App: ${esc(scopeName)}. Change app">${here ? mark(here) : allMark}<span><strong>${esc(scopeName)}</strong><small>${here ? about(here) : `${APPS.length} apps together`}</small></span>${icon('updown')}</summary>
      <div class="drop"><ul>${choice('all', allMark, 'All apps', `${fmt(having(APPMIX, 'all'))} people, each counted once`)}</ul><ul>${APPS.map(a => choice(a.id, mark(a), esc(a.name), about(a))).join('')}</ul><a class="addapp" href="add.html">${icon('plus')}Add app</a></div></details>
    <button class="find" data-find>${icon('search')}Search<kbd>/</kbd></button>
    <nav class="nav" aria-label="Main">${groups.map(g => `<ul>${g.map(k => `<li><a href="${to(file(k))}" ${k === page ? 'aria-current="page"' : ''}>${icon(k)}<span>${label(k)}</span>${k === 'connections' && broken ? `<span class="flag">${icon('warn')}<span class="sr">One service needs attention</span></span>` : k === 'feedback' && news ? `<span class="count">${news}<span class="sr"> new</span></span>` : ''}</a></li>`).join('')}</ul>`).join('')}</nav>
    <div class="me"><span class="face" aria-hidden="true">MO</span><span><strong>Mira Okafor</strong><small>Owner</small></span></div></aside>`);
  document.body.insertAdjacentHTML('beforeend', '<label class="mockbox">Mockup, invented data<select id="state" aria-label="Show this screen as"><option value="ready">With data</option><option value="loading">Loading</option><option value="empty">Empty</option><option value="error">Failed to load</option><option value="late">Numbers are late</option><option value="offline">Connection lost</option><option value="reset">Reset the mockup</option></select></label>');
  const right = document.createElement('div'); main.before(right);
  right.innerHTML = `<header class="bar"><button class="button menu" data-menu aria-label="Open menu" aria-controls="side">${icon('menu')}</button>
    <div class="crumb">${[esc(scopeName), ...crumbs].map((c, i, crumbs) => i < crumbs.length - 1 ? `<span>${c}</span>${icon('next')}` : `<strong>${c}</strong>`).join('')}</div><span class="gap"></span><span class="live" id="live" role="status"></span>
    <div class="pick" role="group" aria-label="Show only" ${scopePlats.length < 2 || states.plain ? 'hidden' : ''}><button data-p="all" aria-pressed="true">All</button>${scopePlats.map(p => `<button class="${p}" data-p="${p}" aria-pressed="false">${icon(p)}${P[p]}</button>`).join('')}</div>
    <label class="range" ${states.plain ? 'hidden' : ''}><span class="sr">Dates</span><select id="range"><option>Last 30 days</option><option>Last 7 days</option><option>Last 90 days</option></select></label></header>`;
  right.append(main); main.id = 'main'; main.tabIndex = -1;
  document.body.insertAdjacentHTML('beforeend', '<div class="toast" role="status"></div>');
  document.body.dataset.platform = 'all';

  $$('[data-p]', right).forEach(b => b.onclick = () => {
    $$('.pick [data-p]').forEach(x => x.setAttribute('aria-pressed', x === b));
    document.body.dataset.platform = b.dataset.p; document.dispatchEvent(new CustomEvent('platform', { detail: b.dataset.p }));
  });
  $$('[data-menu]').forEach(b => b.onclick = () => { const open = $('.side').classList.toggle('open-menu'); (open ? $('.side [data-menu]') : $('.bar [data-menu]')).focus(); });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && $('.side').classList.contains('open-menu')) $('.side [data-menu]').click(); });
  const sw = $('.switch'); document.addEventListener('click', e => { if (!sw.contains(e.target)) sw.open = false; });
  sw.addEventListener('keydown', e => { if (e.key === 'Escape' && sw.open) { e.stopPropagation(); sw.open = false; $('summary', sw).focus(); } });
  document.addEventListener('click', e => { const k = later.find(k => e.target.closest('a')?.getAttribute('href')?.startsWith(`${k}.html`)); if (k) { e.preventDefault(); toast(`${label(k)} is not designed yet`); } });
  $('[data-find]').onclick = () => toast('Search is not part of this mockup');
  $('#range').onchange = e => { e.target.selectedIndex = 0; toast('This mockup has data for 30 days only'); };

  const data = $('[data-ready]'), other = document.createElement('div'); data.after(other); other.setAttribute('aria-live', 'polite');
  // An app without events has nothing to show on report pages.
  const waiting = here?.isNew && !states.always, empty = waiting ? [`${esc(here.name)} has no data yet`, 'Ask your developer to connect the app, then open it once. It appears here a few seconds later.', 'Connect it', `add.html?app=${here.id}&setup=1`] : states.empty;
  const show = s => {
    if (s === 'reset') { try { localStorage.removeItem('dwell-mockup-2'); } catch { /* nothing stored */ } location.href = 'index.html?app=all'; return; }
    if (waiting && ['ready', 'late', 'offline'].includes(s)) s = 'empty';
    document.body.dataset.state = s; $('#state').value = s;
    data.hidden = !['ready', 'late', 'offline'].includes(s);
    $('#live').hidden = !['ready', 'late', 'offline'].includes(s) || !!here?.isNew; $('#live').className = `live ${s === 'offline' ? 'off' : ''}`;
    $('#live').innerHTML = s === 'offline' ? `${icon('warn')}Not live, trying again` : '<i></i>Live'; $('#live').title = s === 'offline' ? 'Numbers are from 14:06. They update by themselves when the connection is back.' : 'This page updates by itself';
    $$('[data-late]').forEach(x => x.hidden = s !== 'late'); $$('[data-ontime]').forEach(x => x.hidden = s === 'late');
    other.innerHTML = s === 'loading' ? `<div class="skeleton"><span class="sr">Loading</span><i></i><i></i><i></i><i></i></div>`
      : s === 'empty' ? `<div class="blank"><span class="face">${icon(page)}</span><h2>${empty[0]}</h2><p class="soft">${empty[1]}</p>${empty[3] ? `<a class="button main" href="${empty[3]}">${empty[2]}</a>` : `<button class="button main">${empty[2]}</button>`}</div>`
      : s === 'error' ? `<div class="blank"><span class="face">${icon('warn')}</span><h2>${states.error[0]}</h2><p class="soft">${states.error[1]}</p><button class="button main" data-retry>Try again</button></div>` : '';
    const r = $('[data-retry]'); if (r) r.onclick = () => { show('loading'); setTimeout(() => show('ready'), 700); };
    if (!data.hidden) window.dispatchEvent(new Event('resize'));
  };
  $('#state').onchange = e => { show(e.target.value); $('.side').classList.remove('open-menu'); };
  show(new URLSearchParams(location.search).get('state') || 'ready');
}

// Every chart has a table form.
function tableToggle(button, chart, table) {
  table.hidden = true;
  button.onclick = () => { table.hidden = !table.hidden; chart.hidden = !table.hidden; button.textContent = table.hidden ? 'Show as table' : 'Show as chart'; window.dispatchEvent(new Event('resize')); };
}

// Smooth line that never goes above or below its points (monotone cubic).
function curve(pts) {
  const n = pts.length, m = pts.slice(1).map((p, i) => (p[1] - pts[i][1]) / (p[0] - pts[i][0]));
  const t = pts.map((_, i) => i === 0 ? m[0] : i === n - 1 ? m[n - 2] : m[i - 1] * m[i] <= 0 ? 0 : 2 / (1 / m[i - 1] + 1 / m[i]));
  return `M${pts[0]}` + pts.slice(1).map((p, i) => { const d = (p[0] - pts[i][0]) / 3; return `C${pts[i][0] + d},${pts[i][1] + t[i] * d} ${p[0] - d},${p[1] - t[i + 1] * d} ${p}`; }).join('');
}
// A round step that gives three to five grid lines.
const nice = max => { const e = 10 ** Math.floor(Math.log10(max / 4)); return [1, 2, 5, 10].map(k => k * e).find(s => s * 5 >= max); };

// series: [{ key, label, color, values }], show(value) formats a number.
function lineChart(el) {
  let at = null, series = [], show = fmt;
  el.tabIndex = 0; el.setAttribute('role', 'img');
  const draw = () => {
    const w = el.clientWidth, h = 300; if (!w || !series.length) return;
    const L = 44, R = 14, T = 10, B = 28, n = series[0].values.length, step = nice(Math.max(...series.flatMap(s => s.values))), lines = Math.ceil(Math.max(...series.flatMap(s => s.values)) / step), max = step * lines;
    const x = i => L + i * (w - L - R) / (n - 1), y = v => T + (1 - v / max) * (h - T - B);
    let s = '';
    for (let k = 0; k <= lines; k++) s += `<line x1="${L}" x2="${w - R}" y1="${y(k * step)}" y2="${y(k * step)}" stroke="var(--${k ? 'hair' : 'line'})"/><text x="${L - 10}" y="${y(k * step) + 4}" text-anchor="end">${fmt(k * step)}</text>`;
    for (let i = 0; i < n; i += w < 560 ? 14 : 7) s += `<text x="${x(i)}" y="${h - 6}" text-anchor="${i ? 'middle' : 'start'}">${dayName(i)}</text>`;
    [...series].reverse().forEach(q => {
      const d = curve(q.values.map((v, i) => [x(i), y(v)]));
      if (q === series[0]) s += `<path d="${d}L${x(n - 1)},${y(0)}L${x(0)},${y(0)}Z" fill="${q.color}" opacity=".07"/>`;
      s += `<path d="${d}" fill="none" stroke="${q.color}" stroke-width="2" stroke-linecap="round"/>`;
    });
    let tip = '';
    if (at !== null) {
      s += `<line x1="${x(at)}" x2="${x(at)}" y1="${T}" y2="${h - B}" stroke="var(--soft)"/>` + series.map(q => `<circle cx="${x(at)}" cy="${y(q.values[at])}" r="5" fill="${q.color}" stroke="var(--panel)" stroke-width="2"/>`).join('');
      tip = `<div class="tip" style="left:${Math.max(0, x(at) > w / 2 ? x(at) - 198 : x(at) + 14)}px;top:${T}px"><strong>${dayName(at, { weekday: 'long', day: 'numeric', month: 'short' })}</strong>${series.map(q => `<div>${P[q.key] ? plat(q.key) : `<span class="${q.key || ''} swatch"><i></i>${q.label}</span>`}<b>${show(q.values[at])}</b></div>`).join('')}</div>`;
    }
    el.innerHTML = `<svg height="${h}" viewBox="0 0 ${w} ${h}" aria-hidden="true">${s}</svg>${tip}`;
    el.toIndex = px => Math.max(0, Math.min(n - 1, Math.round((px - L) / (w - L - R) * (n - 1))));
  };
  const set = i => { if (i !== at) { at = i; draw(); } };
  el.onpointermove = el.onpointerdown = e => el.toIndex && set(el.toIndex(e.clientX - el.getBoundingClientRect().left));
  el.onpointerleave = el.onblur = () => set(null);
  el.onkeydown = e => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) { e.preventDefault(); set(Math.max(0, Math.min(29, at === null ? 29 : at + d))); } if (e.key === 'Escape') set(null); };
  new ResizeObserver(draw).observe(el); addEventListener('resize', draw);
  return (next, format, label) => { series = next; show = format; at = null; el.setAttribute('aria-label', label); draw(); };
}
