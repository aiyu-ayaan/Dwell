// Shared frame and charts of the mockups. All data is invented.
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

// Frame: navigation, project, platform filter, dates and the switch between screen states.
function frame(page, states, crumbs) {
  const groups = [['overview', 'analytics', 'platforms', 'users'], ['config', 'feedback', 'campaigns'], ['search', 'store', 'connections'], ['settings']];
  const names = { search: 'Search and traffic' }, made = { overview: 'index.html', users: 'user.html', config: 'config.html' };
  const label = k => names[k] || k[0].toUpperCase() + k.slice(1);
  const app = $('.app'), main = $('main');
  app.insertAdjacentHTML('beforebegin', '<a class="skip" href="#main">Skip to content</a>');
  app.insertAdjacentHTML('afterbegin', `<aside class="side" id="side"><button class="button menu" data-menu aria-label="Close menu">${icon('close')}</button>
    <label class="project"><span class="mark" aria-hidden="true"><i style="width:16px"></i><i style="width:11px"></i><i style="width:6px"></i></span><span><strong>Fieldnote</strong><small>Dwell</small></span>${icon('updown')}<select aria-label="Project"><option>Fieldnote</option></select></label>
    <button class="find" data-find>${icon('search')}Search<kbd>/</kbd></button>
    <nav class="nav" aria-label="Main">${groups.map(g => `<ul>${g.map(k => `<li><a href="${made[k] || '#'}" ${k === page ? 'aria-current="page"' : ''} ${made[k] ? '' : 'data-later'}>${icon(k)}<span>${label(k)}</span>${k === 'connections' ? `<span class="flag">${icon('warn')}<span class="sr">One connection needs attention</span></span>` : k === 'feedback' ? '<span class="count">12<span class="sr"> new</span></span>' : ''}</a></li>`).join('')}</ul>`).join('')}</nav>
    <div class="me"><span class="face" aria-hidden="true">MO</span><span><strong>Mira Okafor</strong><small>Owner</small></span></div></aside>`);
  document.body.insertAdjacentHTML('beforeend', '<label class="mockbox">Mockup, invented data<select id="state" aria-label="Show this screen as"><option value="ready">With data</option><option value="loading">Loading</option><option value="empty">Empty</option><option value="error">Failed to load</option><option value="late">Import is late</option></select></label>');
  const right = document.createElement('div'); main.before(right);
  right.innerHTML = `<header class="bar"><button class="button menu" data-menu aria-label="Open menu" aria-controls="side">${icon('menu')}</button>
    <div class="crumb">${crumbs.map((c, i) => i < crumbs.length - 1 ? `<span>${c}</span>${icon('next')}` : `<strong>${c}</strong>`).join('')}</div><span class="gap"></span>
    <div class="pick" role="group" aria-label="Platform"><button data-p="all" aria-pressed="true">All</button>${Object.keys(P).map(p => `<button class="${p}" data-p="${p}" aria-pressed="false">${icon(p)}${P[p]}</button>`).join('')}</div>
    <label class="range"><span class="sr">Dates</span><select id="range"><option>Last 30 days</option><option>Last 7 days</option><option>Last 90 days</option></select></label></header>`;
  right.append(main); main.id = 'main'; main.tabIndex = -1;
  document.body.insertAdjacentHTML('beforeend', '<div class="toast" role="status"></div>');
  document.body.dataset.platform = 'all';

  $$('[data-p]', right).forEach(b => b.onclick = () => {
    $$('.pick [data-p]').forEach(x => x.setAttribute('aria-pressed', x === b));
    document.body.dataset.platform = b.dataset.p; document.dispatchEvent(new CustomEvent('platform', { detail: b.dataset.p }));
  });
  $$('[data-menu]').forEach(b => b.onclick = () => { const open = $('.side').classList.toggle('open-menu'); (open ? $('.side [data-menu]') : $('.bar [data-menu]')).focus(); });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && $('.side').classList.contains('open-menu')) $('.side [data-menu]').click(); });
  $$('[data-later]').forEach(a => a.onclick = e => { e.preventDefault(); toast(`${$('span', a).textContent} is not part of this mockup`); });
  $('[data-find]').onclick = () => toast('Search is not part of this mockup');
  $('#range').onchange = e => { e.target.selectedIndex = 0; toast('This mockup has data for 30 days only'); };

  const data = $('[data-ready]'), other = document.createElement('div'); data.after(other); other.setAttribute('aria-live', 'polite');
  const show = s => {
    document.body.dataset.state = s; $('#state').value = s;
    data.hidden = !['ready', 'late'].includes(s);
    $$('[data-late]').forEach(x => x.hidden = s !== 'late'); $$('[data-ontime]').forEach(x => x.hidden = s === 'late');
    other.innerHTML = s === 'loading' ? `<div class="skeleton"><span class="sr">Loading</span><i></i><i></i><i></i><i></i></div>`
      : s === 'empty' ? `<div class="blank"><span class="face">${icon(page)}</span><h2>${states.empty[0]}</h2><p class="soft">${states.empty[1]}</p><button class="button main">${states.empty[2]}</button></div>`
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
      tip = `<div class="tip" style="left:${Math.max(0, x(at) > w / 2 ? x(at) - 198 : x(at) + 14)}px;top:${T}px"><strong>${dayName(at, { weekday: 'long', day: 'numeric', month: 'short' })}</strong>${series.map(q => `<div>${q.key ? plat(q.key) : `<span>${q.label}</span>`}<b>${show(q.values[at])}</b></div>`).join('')}</div>`;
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
