// Invented data for the mockups. An app is one product with its platforms. Added apps are kept in this browser only.
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const store = (() => { try { return JSON.parse(localStorage.getItem('dwell-mockup')) || {}; } catch { return {}; } })();
const save = () => { try { localStorage.setItem('dwell-mockup', JSON.stringify(store)); } catch { /* private window: changes last until the page closes */ } };
const APPS = [
  { id: 'fieldnote', name: 'Fieldnote', p: ['web', 'desktop', 'android'], signin: 'shared' },
  { id: 'scan', name: 'Scan', p: ['android'], signin: 'shared' },
  { id: 'boards', name: 'Boards', p: ['web', 'desktop'], signin: 'shared' },
  ...(store.apps || []).map(a => ({ ...a, isNew: true })) ];
const LIVE = APPS.filter(a => !a.isNew);
const appOf = id => APPS.find(a => a.id === id);
const scope = (() => { const q = new URLSearchParams(location.search).get('app') ?? store.scope; return appOf(q) ? q : 'all'; })();
store.scope = scope; save();
const here = appOf(scope), all = !here;                     // all: every app together
const scopeName = here ? here.name : 'All apps', scopePlats = Object.keys(P).filter(p => (here ? [here] : LIVE).some(a => a.p.includes(p)));
const mark = (a, cls = '') => `<span class="appmark ${a.isNew ? '' : a.id} ${cls}" aria-hidden="true">${esc(a.name[0].toUpperCase())}</span>`;
const appTag = a => `<span class="apptag">${mark(a, 'tiny')}${esc(a.name)}</span>`;
const inScope = id => all || id === scope;
const to = (page, app = scope) => `${page}.html?app=${app}`;

// People by the exact set of platforms they use. The parts never overlap, so they add up.
const MIX = {
  fieldnote: { 'web': 2340, 'desktop': 1003, 'android': 1098, 'web desktop': 742, 'web android': 489, 'desktop android': 211, 'web desktop android': 331 },
  scan: { 'android': 2870 },
  boards: { 'web': 940, 'desktop': 240, 'web desktop': 240 },
  all: { 'web': 2342, 'desktop': 1057, 'android': 2847, 'web desktop': 780, 'web android': 850, 'desktop android': 303, 'web desktop android': 420 } };
// The same people by the exact set of apps.
const APPMIX = { 'fieldnote': 4509, 'scan': 1730, 'boards': 610, 'fieldnote scan': 940, 'fieldnote boards': 610, 'scan boards': 45, 'fieldnote scan boards': 155 };
const add = a => a.reduce((x, y) => x + y, 0);
const having = (parts, k) => add(Object.entries(parts).filter(([s]) => k === 'all' || s.split(' ').includes(k)).map(([, n]) => n));
const people = (app, p = 'all') => MIX[app] ? having(MIX[app], p) : 0;

// Weekends: less desktop, more Android.
const wave = (base, grow, weekend, seed, dp = 0) => Array.from({ length: 30 }, (_, i) => { const d = day(i).getUTCDay(); return +(base * (1 + grow * i / 29) * (d === 0 || d === 6 ? weekend : 1) * (1 + .035 * Math.sin(i * 2.3 + seed))).toFixed(dp); });
const DAILY = {
  fieldnote: { active: { web: [1080, .12, .8, 1], desktop: [700, .16, .42, 2], android: [400, .22, 1.18, 3] }, fresh: { web: [31, .2, .8, 1], desktop: [9, .25, .42, 2], android: [11, .3, 1.18, 3] }, visits: { web: [1500, .1, .8, 1], desktop: [1180, .15, .42, 2], android: [760, .2, 1.18, 3] }, time: { all: [14, 0, .7, 4], web: [6, 0, 1, 5], desktop: [31, 0, .8, 6], android: [4, 0, 1.2, 7] } },
  scan: { active: { android: [610, .3, 1.3, 4] }, fresh: { android: [38, .4, 1.3, 5] }, visits: { android: [980, .3, 1.3, 6] }, time: { all: [3, 0, 1.1, 2], android: [3, 0, 1.1, 2] } },
  boards: { active: { web: [300, -.08, .35, 6], desktop: [140, .05, .3, 7] }, fresh: { web: [9, -.1, .35, 1], desktop: [3, .1, .3, 3] }, visits: { web: [520, -.06, .35, 5], desktop: [260, .05, .3, 4] }, time: { all: [22, 0, .8, 1], web: [18, 0, .8, 2], desktop: [34, 0, .8, 3] } },
  all: { time: { all: [11, 0, .9, 3], web: [8, 0, .9, 5], desktop: [32, 0, .8, 6], android: [4, 0, 1.2, 7] } } };
const merge = (lists, f) => lists[0].map((_, i) => Math.round(add(lists.map(l => l[i])) * f));
// Merged people are fewer than the sum, because one person can be in several apps or platforms. Sessions do add up.
function daily(kind, app, p = 'all') {
  if (kind === 'time') return wave(...DAILY[app].time[p], 1);
  if (app === 'all') return merge(LIVE.filter(a => p === 'all' || a.p.includes(p)).map(a => daily(kind, a.id, p)), { active: .9, fresh: .94, visits: 1 }[kind]);
  const own = DAILY[app][kind];
  if (p !== 'all') return wave(...own[p]);
  return merge(Object.values(own).map(w => wave(...w)), kind === 'active' && Object.keys(own).length > 1 ? .85 : 1);
}
const mins = m => m < 60 ? `${Math.round(m)} min` : `${Math.floor(m / 60)} h ${Math.round(m % 60)} min`;
const METRICS = [
  { id: 'active', name: 'Active people', show: fmt, note: 'per day', delta: { fieldnote: 8, scan: 21, boards: -4, all: 10 } },
  { id: 'fresh', name: 'New people', show: fmt, note: 'per day', delta: { fieldnote: 12, scan: 28, boards: -9, all: 15 } },
  { id: 'visits', name: 'Sessions', show: fmt, note: 'per day', delta: { fieldnote: 5, scan: 19, boards: -3, all: 7 } },
  { id: 'time', name: 'Time per person, median', show: mins, note: 'on an active day', delta: { fieldnote: -3, scan: 0, boards: 2, all: -1 } } ];
const valueOf = (kind, app, p = 'all') => kind === 'active' ? people(app, p) : kind === 'time' ? DAILY[app].time[p][0] : add(daily(kind, app, p));

// Day 1, 7 and 30. The first row counts a return on any platform, or in any app.
const RETAIN = { all: [44, 30, 20], fieldnote: [41, 27, 18], scan: [29, 14, 7], boards: [48, 36, 27] };
const RETAIN_P = { fieldnote: { web: [34, 18, 9], desktop: [52, 38, 29], android: [38, 22, 13] }, scan: { android: [29, 14, 7] }, boards: { web: [45, 33, 24], desktop: [50, 39, 30] }, all: { web: [37, 21, 12], desktop: [52, 38, 29], android: [33, 18, 10] } };
// Median, average, and the time 9 of 10 people stay below, in minutes.
const TIME = { fieldnote: { desktop: [31, 52, 134], web: [6, 14, 38], android: [4, 7, 16] }, scan: { android: [3, 4, 9] }, boards: { desktop: [34, 49, 118], web: [18, 27, 66] }, all: { desktop: [32, 51, 131], web: [8, 17, 45], android: [4, 6, 13] } };

const FEEDBACK = [
  { app: 'fieldnote', p: 'desktop', v: '2.8.1', when: '3 hours ago', text: 'Export to PDF loses my page breaks. Everything else about it is great.', from: 'Export to PDF', score: 4 },
  { app: 'scan', p: 'android', v: '1.6.0', when: '5 hours ago', text: 'Receipts come out crooked when the table is dark.', from: 'Bug report', bug: 1 },
  { app: 'fieldnote', p: 'android', v: '2.3.7', when: 'yesterday', text: 'Search is slow with many notes. It takes about five seconds.', from: 'Bug report', bug: 1 },
  { app: 'boards', p: 'web', v: '3.2', when: 'yesterday', text: 'I want to see who changed a card.', from: 'First month', score: 4 },
  { app: 'scan', p: 'android', v: '1.6.0', when: '20 December', text: 'Fast, and the text is right almost every time.', from: 'After 10 scans', score: 5 },
  { app: 'fieldnote', p: 'web', v: '5.1', when: '19 December', text: 'I moved from paper to this in a week.', from: 'First month', score: 5 },
  { app: 'boards', p: 'desktop', v: '1.9.2', when: '18 December', text: 'Dragging a card feels heavy on a big board.', from: 'Bug report', bug: 1 } ];
// Service, app, headline number, what it counts, last day with data, broken?
const SERVICES = [
  { s: 'Search Console', app: 'fieldnote', n: 18240, what: 'Clicks', until: '18 Dec' }, { s: 'Search Console', app: 'boards', n: 3110, what: 'Clicks', until: '18 Dec' },
  { s: 'Google Analytics', app: 'fieldnote', n: 41706, what: 'Sessions', until: '20 Dec' }, { s: 'Google Analytics', app: 'boards', n: 9382, what: 'Sessions', until: '20 Dec' },
  { s: 'Google Play', app: 'fieldnote', n: 4.4, what: 'Average rating', until: '19 Dec', stopped: 1 }, { s: 'Google Play', app: 'scan', n: 4.7, what: 'Average rating', until: '20 Dec' } ];
