// One tab of a website. The address says how many events it makes.
import { createDwell } from '../../src/index.ts';

const dwell = createDwell({ url: location.origin, appKey: 'app_tab', version: '1' });
const asked = new URLSearchParams(location.search);
if (asked.has('consent')) dwell.setConsent(true);
for (let i = 0; i < Number(asked.get('events')); i++) dwell.track('step', { i });
await dwell.flush();
parent.postMessage('done', location.origin);
