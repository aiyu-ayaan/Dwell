// One tab of a website. The address says how many events it makes.
import { createDwell } from '../../src/index.ts';

const dwell = createDwell({ url: location.origin, appKey: 'app_tab', version: '1' });
for (let i = 0; i < Number(new URLSearchParams(location.search).get('events')); i++) dwell.track('step', { i });
await dwell.flush();
parent.postMessage('done', location.origin);
