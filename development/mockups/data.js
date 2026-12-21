// Invented data for the mockups. An app is one product with its platforms. Added apps are kept in this browser only.
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const store = (() => { try { return JSON.parse(localStorage.getItem('dwell-mockup-2')) || {}; } catch { return {}; } })();
const save = () => { try { localStorage.setItem('dwell-mockup-2', JSON.stringify(store)); } catch { /* private window: changes last until the page closes */ } };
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
  { id: 'active', name: 'People', show: fmt, help: 'People who used it at least once that day.', delta: { fieldnote: 8, scan: 21, boards: -4, all: 10 } },
  { id: 'fresh', name: 'New people', show: fmt, help: 'People who opened it for the first time that day.', delta: { fieldnote: 12, scan: 28, boards: -9, all: 15 } },
  { id: 'visits', name: 'Visits', show: fmt, help: 'How many times it was used that day. One person can visit often.', delta: { fieldnote: 5, scan: 19, boards: -3, all: 7 } },
  { id: 'time', name: 'Typical time per person', show: mins, help: 'Half of the people used it for less time that day, half for more.', delta: { fieldnote: -3, scan: 0, boards: 2, all: -1 } } ];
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
  { s: 'Google Analytics', app: 'fieldnote', n: 41706, what: 'Visits', until: '20 Dec' }, { s: 'Google Analytics', app: 'boards', n: 9382, what: 'Visits', until: '20 Dec' },
  { s: 'Google Play', app: 'fieldnote', n: 4.4, what: 'Average rating', until: '19 Dec', stopped: 1 }, { s: 'Google Play', app: 'scan', n: 4.7, what: 'Average rating', until: '20 Dec' } ];

// Config. Every key belongs to one app. A rule reaches a share of the people on some platforms. The first fitting rule decides.
// when: condition chips [icon or '', text]; part: share of those people the condition fits; pct: a rollout that can be moved.
const YES = 'On', NO = 'Off';
const KEYS = {
  fieldnote: [
    { k: 'pdf_export', name: 'Export to PDF', type: 'On or off', about: 'Shows the “Export to PDF” button', def: NO, rules: [
      { p: ['android'], part: 42, when: [['android', 'Android'], ['', 'Versions older than 2.4.0']], note: 'Older versions crash when they export.', v: NO },
      { p: ['web'], pct: 50, when: [['web', 'Web']], v: YES }, { p: ['desktop', 'android'], when: [['desktop', 'Desktop'], ['android', 'Android']], v: YES }],
      log: [['Web from 25% to 50% of people', 'Mira', '18 December, 10:14', { rule: 1, pct: 25 }], ['Switched off on Android versions older than 2.4.0', 'Jonas', '16 December, 17:52'], ['Web from 0% to 25% of people', 'Mira', '15 December, 09:30', { rule: 1, pct: 0 }], ['Created', 'Jonas', '11 December, 14:05']] },
    { k: 'max_upload_mb', name: 'Largest file size', unit: ' MB', type: 'Number', about: 'The biggest file a person can add', def: '50', rules: [{ p: ['desktop'], when: [['desktop', 'Desktop']], v: '200' }], log: [['Desktop from 50 to 200', 'Jonas', '2 December, 11:20'], ['Created', 'Jonas', '3 November, 09:12']] },
    { k: 'min_version', name: 'Oldest version allowed', unit: ' or newer', type: 'Text', about: 'People with an older version are asked to update', def: 'Any version', rules: [{ p: ['desktop'], when: [['desktop', 'Desktop']], v: '2.6.0' }, { p: ['android'], when: [['android', 'Android']], v: '2.2.0' }], log: [['Android from 2.0.0 to 2.2.0', 'Mira', '28 November, 16:40'], ['Created', 'Mira', '3 November, 09:10']] },
    { k: 'new_editor', name: 'New editor', type: 'On or off', about: 'Shows the redesigned editor instead of the old one', def: NO, rules: [{ p: ['desktop'], pct: 20, when: [['desktop', 'Desktop']], v: YES }], log: [['Desktop from 5% to 20% of people', 'Jonas', '17 December, 13:00', { rule: 0, pct: 5 }], ['Created', 'Jonas', '9 December, 10:31']] },
    { k: 'maintenance_notice', name: 'Message at the top of the app', type: 'Text', about: 'A short message for everyone, for example during maintenance', def: 'No message', rules: [], log: [['Created', 'Mira', '3 November, 09:15']] } ],
  scan: [
    { k: 'pdf_export', name: 'Export to PDF', type: 'On or off', about: 'Saves a scan as PDF', def: YES, rules: [], log: [['Created', 'Jonas', '14 October, 12:00']] },
    { k: 'auto_crop', name: 'Find the paper automatically', type: 'On or off', about: 'Finds the edges of the paper', def: NO, rules: [{ p: ['android'], pct: 60, when: [['android', 'Android']], v: YES }], log: [['Android from 30% to 60% of people', 'Jonas', '19 December, 15:22', { rule: 0, pct: 30 }], ['Created', 'Jonas', '1 December, 09:00']] },
    { k: 'max_upload_mb', name: 'Largest file size', unit: ' MB', type: 'Number', about: 'The biggest file a person can add', def: '20', rules: [], log: [['Created', 'Jonas', '14 October, 12:02']] },
    { k: 'min_version', name: 'Oldest version allowed', unit: ' or newer', type: 'Text', about: 'People with an older version are asked to update', def: '1.4.0', rules: [], log: [['Created', 'Jonas', '14 October, 12:03']] } ],
  boards: [
    { k: 'live_cursors', name: 'See where others point', type: 'On or off', about: 'Shows where others point on a board', def: NO, rules: [{ p: ['web', 'desktop'], pct: 25, when: [['web', 'Web'], ['desktop', 'Desktop']], v: YES }], log: [['Web and Desktop from 10% to 25% of people', 'Mira', '12 December, 10:02', { rule: 0, pct: 10 }], ['Created', 'Mira', '5 December, 14:18']] },
    { k: 'max_upload_mb', name: 'Largest file size', unit: ' MB', type: 'Number', about: 'The biggest file a person can add', def: '100', rules: [], log: [['Created', 'Mira', '20 September, 08:45']] },
    { k: 'min_version', name: 'Oldest version allowed', unit: ' or newer', type: 'Text', about: 'People with an older version are asked to update', def: 'Any version', rules: [{ p: ['desktop'], when: [['desktop', 'Desktop']], v: '1.8.0' }], log: [['Created', 'Mira', '20 September, 08:47']] } ] };
const clone = x => JSON.parse(JSON.stringify(x));
// A copied key keeps only the rules for platforms the other app has.
const copyKey = (key, a, from) => ({ ...clone(key), off: false, rules: clone(key.rules).filter(r => r.p.some(p => a.p.includes(p))).map(r => ({ ...r, p: r.p.filter(p => a.p.includes(p)), when: r.when.filter(([i]) => !P[i] || a.p.includes(i)) })), log: [[`Copied from ${from}`, 'You', 'just now']] });
function keysOf(app) {
  store.keys ||= {}; const a = appOf(app);
  if (!store.keys[app]) store.keys[app] = KEYS[app] ? clone(KEYS[app]) : a.copy ? keysOf(a.copy).map(k => copyKey(k, a, appOf(a.copy).name)) : [];
  return store.keys[app];
}
// Values one platform receives: [[value, percent], ...].
function gets(key, p) {
  let left = 100; const out = {}, give = (v, n) => n > 0 && (out[v] = (out[v] || 0) + n);
  if (key.off) return [[NO, 100]];
  for (const r of key.rules) if (r.p.includes(p)) { const n = left * (r.pct ?? r.part ?? 100) / 100; give(r.v, n); left -= n; }
  give(key.def, left); return Object.entries(out).map(([v, n]) => [v, Math.round(n)]);
}

// Features: share of people on each platform who used it in 30 days, and times per person.
const EVENTS = {
  fieldnote: [['note_created', { web: .64, desktop: .81, android: .58 }, 14], ['document_exported', { web: .12, desktop: .44, android: .09 }, 5], ['link_shared', { web: .31, desktop: .14, android: .11 }, 3], ['search_used', { web: .42, desktop: .52, android: .47 }, 8], ['photo_added', { web: .05, desktop: .08, android: .36 }, 6]],
  scan: [['scan_started', { android: .92 }, 11], ['text_recognised', { android: .77 }, 9], ['scan_shared', { android: .48 }, 4], ['folder_created', { android: .16 }, 2]],
  boards: [['board_opened', { web: .95, desktop: .97 }, 32], ['card_created', { web: .61, desktop: .72 }, 18], ['member_invited', { web: .22, desktop: .09 }, 2], ['card_commented', { web: .38, desktop: .33 }, 7]] };
const FUNNELS = {
  fieldnote: ['Write and export', '7 days', [['Creates a note', { web: .64, desktop: .81, android: .58 }], ['Adds a second page', { web: .33, desktop: .62, android: .21 }], ['Exports it', { web: .08, desktop: .39, android: .05 }]]],
  scan: ['Scan and share', '1 day', [['Starts a scan', { android: .92 }], ['Text is recognised', { android: .77 }], ['Shares it', { android: .41 }]]],
  boards: ['Start a team board', '14 days', [['Opens a board', { web: .95, desktop: .97 }], ['Creates a card', { web: .61, desktop: .72 }], ['Invites someone', { web: .19, desktop: .08 }]]] };
// People who did something, each counted once, from the sets of platforms people use.
const did = (app, rate, p = 'all') => p !== 'all' ? people(app, p) * (rate[p] || 0) : add(Object.entries(MIX[app]).map(([set, n]) => n * (1 - set.split(' ').reduce((q, x) => q * (1 - (rate[x] || 0)), 1))));
const VERSIONS = {
  fieldnote: { web: [['5.1', 96], ['5.0', 4]], desktop: [['2.8.1', 61], ['2.7.4', 27], ['Older', 12]], android: [['2.4.1', 41], ['2.4.0', 17], ['2.3.7', 33], ['Older', 9]] },
  scan: { android: [['1.6.0', 72], ['1.5.2', 20], ['Older', 8]] }, boards: { web: [['3.2', 100]], desktop: [['1.9.2', 70], ['1.8.0', 22], ['Older', 8]] } };
// Active before and still active, and active earlier but not in these 30 days.
const RETURNING = { fieldnote: 3870, scan: 1180, boards: 1010, all: 4480 }, QUIET = { fieldnote: 905, scan: 812, boards: 164, all: 1640 };
// Second platform or app of a person, by which one came first. Both directions add up to the overlap.
const MOVES = {
  fieldnote: [['web', 'desktop', 861], ['web', 'android', 655], ['desktop', 'android', 431], ['desktop', 'web', 212], ['android', 'web', 165], ['android', 'desktop', 111]], scan: [], boards: [['web', 'desktop', 171], ['desktop', 'web', 69]],
  all: [['web', 'desktop', 962], ['web', 'android', 905], ['desktop', 'android', 566], ['android', 'web', 365], ['desktop', 'web', 238], ['android', 'desktop', 157]] };
const APPMOVES = [['fieldnote', 'scan', 742], ['fieldnote', 'boards', 590], ['scan', 'fieldnote', 353], ['boards', 'fieldnote', 175], ['boards', 'scan', 142], ['scan', 'boards', 58]];
const PEOPLE = [
  { id: 'u_48213', name: 'Anna Keller', apps: ['fieldnote'], p: ['web', 'desktop', 'android'], days: 26, seen: 'today, 14:06', from: 'Germany' },
  { id: 'u_51877', name: 'Tomás Rivera', apps: ['fieldnote', 'scan'], p: ['web', 'android'], days: 19, seen: 'today, 13:51', from: 'Spain' },
  { id: 'u_50102', name: 'Priya Nair', apps: ['fieldnote', 'scan', 'boards'], p: ['web', 'desktop', 'android'], days: 28, seen: 'today, 13:40', from: 'India' },
  { id: 'i_7c1e90', name: '', apps: ['scan'], p: ['android'], days: 3, seen: 'today, 13:22', from: 'Brazil' },
  { id: 'u_33950', name: 'Lars Holm', apps: ['boards'], p: ['web', 'desktop'], days: 21, seen: 'today, 12:58', from: 'Denmark' },
  { id: 'u_52240', name: 'Mei Tanaka', apps: ['scan'], p: ['android'], days: 11, seen: 'today, 11:15', from: 'Japan' },
  { id: 'i_b20f4d', name: '', apps: ['fieldnote'], p: ['web'], days: 1, seen: 'today, 10:47', from: 'France' },
  { id: 'u_41006', name: 'Samuel Osei', apps: ['fieldnote', 'boards'], p: ['web', 'desktop'], days: 17, seen: 'yesterday, 19:30', from: 'Ghana' },
  { id: 'u_49118', name: 'Eline de Vries', apps: ['fieldnote'], p: ['desktop'], days: 14, seen: 'yesterday, 16:02', from: 'Netherlands' },
  { id: 'u_29874', name: 'Noah Clarke', apps: ['boards'], p: ['web'], days: 8, seen: '18 December', from: 'Canada' } ];

// Plain words for what people do. The developer's name stays visible in small letters.
const ACTIONS = { note_created: 'Created a note', document_exported: 'Exported a document', link_shared: 'Shared a link', search_used: 'Searched', photo_added: 'Added a photo', scan_started: 'Started a scan', text_recognised: 'Got the text from a scan', scan_shared: 'Shared a scan', folder_created: 'Made a folder', board_opened: 'Opened a board', card_created: 'Added a card', member_invited: 'Invited someone', card_commented: 'Commented on a card',
  survey_answered: 'Answered a question', session_start: 'Opened the app', app_updated: 'Updated the app', signed_in: 'Signed in', signed_up: 'Created an account', first_open: 'Opened it for the first time' };
const dev = name => `<code class="dev" title="Name your developers use">${esc(name)}</code>`;
const keyName = key => key.name || key.k;
const say = (key, v) => /^\d/.test(v) ? v + (key.unit || '') : v; // 50 becomes 50 MB
const BACK = ['Next day', 'After 7 days', 'After 30 days'];

// Where people are. Each person has one main country: the one they used the app from on most days.
// Shares in percent for each app. What is missing from 100 is not known, for example behind some company networks.
const COUNTRIES = {
  fieldnote: { IN: 19, US: 16, DE: 14, GB: 9, FR: 7, NL: 5, BR: 4.5, ES: 4, CA: 3.5, SE: 2.5, PL: 2.4, AU: 2.2, IT: 2, SG: 1.6, KE: 1.2, MX: 1.1, ZA: .9, NZ: .6, MT: .3 },
  scan: { BR: 24, IN: 22, ID: 11, JP: 8, MX: 7, US: 6, NG: 4.5, PH: 4, TR: 3, EG: 2.4, VN: 2, KE: 1.4, ES: 1.1, SG: .9, MU: .2 },
  boards: { DK: 21, US: 19, DE: 13, GB: 11, CA: 8, NL: 7, SE: 6, GH: 3, AU: 2.5, IE: 2.2, SG: 1.8, FR: 1.5 } };
// Region, places near, and share of the people in that country. The rest is in many small places.
const CITIES = {
  IN: [['Karnataka', 'Bengaluru', 24], ['Maharashtra', 'Mumbai', 19], ['Delhi', 'Delhi', 14], ['Tamil Nadu', 'Chennai', 9]], US: [['California', 'San Francisco', 13], ['New York', 'New York', 12], ['Texas', 'Austin', 8], ['Washington', 'Seattle', 6]],
  DE: [['Berlin', 'Berlin', 21], ['Hamburg', 'Hamburg', 14], ['Bavaria', 'Munich', 12], ['Hesse', 'Frankfurt', 7]], GB: [['England', 'London', 38], ['England', 'Manchester', 9], ['Scotland', 'Edinburgh', 7]], BR: [['São Paulo', 'São Paulo', 31], ['Rio de Janeiro', 'Rio de Janeiro', 15], ['Minas Gerais', 'Belo Horizonte', 8]],
  FR: [['Île-de-France', 'Paris', 36], ['Auvergne-Rhône-Alpes', 'Lyon', 9]], JP: [['Tokyo', 'Tokyo', 34], ['Osaka', 'Osaka', 16]], ID: [['Jakarta', 'Jakarta', 33], ['East Java', 'Surabaya', 12]], NL: [['North Holland', 'Amsterdam', 29], ['South Holland', 'Rotterdam', 14]], DK: [['Capital Region', 'Copenhagen', 47], ['Central Denmark', 'Aarhus', 18]],
  MX: [['Mexico City', 'Mexico City', 37], ['Jalisco', 'Guadalajara', 11]], CA: [['Ontario', 'Toronto', 31], ['British Columbia', 'Vancouver', 16]], ES: [['Madrid', 'Madrid', 28], ['Catalonia', 'Barcelona', 25]] };
const SMALL = 10; // places with fewer people are not named
// People for each country and '' for not known. All parts together are exactly the number of people.
function countriesOf(app, p = 'all') {
  const total = people(app, p);
  if (app !== 'all') {
    const out = Object.fromEntries(Object.entries(COUNTRIES[app]).map(([c, s]) => [c, Math.round(total * s / 100)]));
    return { ...out, '': total - add(Object.values(out)) };
  }
  // Someone with two apps counts once: between the biggest app and all apps added, so that everything adds up to the total.
  const parts = LIVE.filter(a => p === 'all' || a.p.includes(p)).map(a => countriesOf(a.id, p)), keys = [...new Set(parts.flatMap(Object.keys))].filter(Boolean);
  const low = k => Math.max(...parts.map(x => x[k] || 0)), sum = k => add(parts.map(x => x[k] || 0)), every = [...keys, ''];
  const f = (total - add(every.map(low))) / (add(every.map(sum)) - add(every.map(low)) || 1), out = Object.fromEntries(keys.map(k => [k, Math.round(low(k) + (sum(k) - low(k)) * f)]));
  return { ...out, '': total - add(Object.values(out)) };
}
function citiesOf(code, n) {
  const named = (CITIES[code] || []).map(([region, city, s]) => ({ region, city, n: Math.round(n * s / 100) })).filter(c => c.n >= SMALL);
  return { named, rest: n - add(named.map(c => c.n)) };
}
const countryName = c => c ? new Intl.DisplayNames('en', { type: 'region' }).of(c) : 'Not known';

// Live data. The product gets it over one WebSocket; here a timer invents it.
const NOW = { fieldnote: 143, scan: 61, boards: 38, all: 224 }; // people using it at this moment, each counted once
function invent(app) { // one thing somebody just did
  const a = appOf(app === 'all' ? ['fieldnote', 'fieldnote', 'scan', 'boards'][Math.floor(Math.random() * 4)] : app), [name, rate] = EVENTS[a.id][Math.floor(Math.random() * EVENTS[a.id].length)];
  const p = Object.keys(rate)[Math.floor(Math.random() * Object.keys(rate).length)], c = Object.keys(COUNTRIES[a.id])[Math.floor(Math.random() * 6)];
  return { app: a, p, text: ACTIONS[name], from: countryName(c), at: new Date() };
}
