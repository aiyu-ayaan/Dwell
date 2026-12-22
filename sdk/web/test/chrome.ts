// A real Chrome without a window, driven through its own protocol. CHROME names another one.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const program = [process.env.CHROME, 'google-chrome', 'chromium', 'chromium-browser'].find(name => name && spawnSync(name, ['--version']).status === 0);
/** For the tests: why they are skipped, or false. */
export const missing = !program && 'no Chrome';

const pause = (ms: number) => new Promise(done => setTimeout(done, ms));

/** `settings` are those of the person, as Chrome keeps them. */
export async function chrome(settings: object = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'dwell-chrome-'));
  mkdirSync(join(folder, 'Default'));
  writeFileSync(join(folder, 'Default/Preferences'), JSON.stringify(settings));
  const browser = spawn(program!, ['--headless=new', '--no-first-run', '--no-sandbox', '--disable-gpu', '--remote-debugging-port=0', `--user-data-dir=${folder}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const socket = await new Promise<string>((good, bad) => {
    let text = '';
    browser.stderr.on('data', data => { const found = /ws:\/\/\S+/.exec(text += data); if (found) good(found[0]); });
    browser.once('exit', () => bad(new Error(`Chrome did not start: ${text}`)));
  });
  const base = `http://${new URL(socket).host}`;

  async function open(url: string) {
    const target = await (await fetch(`${base}/json/new?about:blank`, { method: 'PUT' })).json() as { id: string; webSocketDebuggerUrl: string };
    const line = new WebSocket(target.webSocketDebuggerUrl), waiting = new Map<number, (answer: any) => void>(), errors: string[] = []; // any: each command has its own answer
    let number = 0;
    await new Promise(done => line.onopen = done);
    line.onmessage = message => {
      const m = JSON.parse(String(message.data));
      if (m.id) { waiting.get(m.id)?.(m); waiting.delete(m.id); }
      if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
      if (m.method === 'Log.entryAdded' && m.params.entry.source === 'security') errors.push(m.params.entry.text);
    };
    const send = (method: string, params: object = {}) => new Promise<any>((good, bad) => { // any: as above
      waiting.set(++number, m => m.error ? bad(new Error(`${method}: ${m.error.message}`)) : good(m.result));
      line.send(JSON.stringify({ id: number, method, params }));
    });
    for (const part of ['Runtime', 'Page', 'Network', 'Log']) await send(`${part}.enable`);
    const tab = {
      errors, send,
      /** The value of an expression in the page. */
      async read<T = any>(expression: string): Promise<T> { // any: the test knows what it asked for
        const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, userGesture: true });
        if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
        return result.value;
      },
      async until(expression: string) { for (let i = 0; i < 200; i++) { if (await tab.read(`!!(${expression})`).catch(() => false)) return; await pause(25); } throw new Error(`never: ${expression}`); },
      async go(to: string) { await send('Page.navigate', { url: to }); await tab.until(`document.readyState === 'complete' && location.href !== 'about:blank'`); },
      size: (width: number, height: number) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }),
      media: (scheme: 'light' | 'dark', forced: 'active' | 'none' = 'none') => send('Emulation.setEmulatedMedia', { features: [{ name: 'forced-colors', value: forced }, { name: 'prefers-color-scheme', value: scheme }, { name: 'prefers-reduced-motion', value: 'reduce' }] }),
      offline: (offline: boolean) => send('Network.emulateNetworkConditions', { offline, latency: 0, downloadThroughput: -1, uploadThroughput: -1 }),
      type: (text: string) => send('Input.insertText', { text }),
      async key(key: string, modifiers = 0) {
        const code = { Tab: 9, Enter: 13, Escape: 27, ' ': 32, ArrowRight: 39, ArrowLeft: 37 }[key] ?? key.toUpperCase().charCodeAt(0), text = key === 'Enter' ? '\r' : key.length === 1 ? key : undefined;
        const event = { key, code: key === ' ' ? 'Space' : key.length === 1 ? `Key${key.toUpperCase()}` : key, windowsVirtualKeyCode: code, modifiers };
        await send('Input.dispatchKeyEvent', { ...event, type: text && !(modifiers & 2) ? 'keyDown' : 'rawKeyDown', text: modifiers & 2 ? undefined : text });
        await send('Input.dispatchKeyEvent', { ...event, type: 'keyUp' });
      },
      async press(x: number, y: number) { for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); },
      async picture(file: string) { writeFileSync(file, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); },
      async tree(): Promise<{ role: string; name: string; checked?: string; description?: string }[]> {
        await send('Accessibility.enable');
        const { nodes } = await send('Accessibility.getFullAXTree');
        return nodes.filter((n: any) => !n.ignored).map((n: any) => ({ role: n.role?.value, name: n.name?.value ?? '', checked: n.properties?.find((p: any) => p.name === 'checked')?.value.value, description: n.description?.value })); // any: as above
      },
      front: () => send('Page.bringToFront'),
      close: async () => { await fetch(`${base}/json/close/${target.id}`); line.close(); },
    };
    if (url) await tab.go(url);
    return tab;
  }

  return {
    open,
    async stop() {
      const ended = new Promise(done => browser.once('exit', done));
      browser.kill(); await ended;
      rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    },
  };
}
export type Tab = Awaited<ReturnType<Awaited<ReturnType<typeof chrome>>['open']>>;
