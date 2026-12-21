// The main process owns the client, so all windows are one install.
import { app, BrowserWindow, ipcMain, net, protocol } from 'electron';
import { createDwell, type NodeDwell } from 'dwell-sdk/node';
import { dirname, join, normalize, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url)), PAGE = 'app://page/', SDK = dirname(fileURLToPath(import.meta.resolve('dwell-sdk/bridge')));
let dwell: NodeDwell, ended = false;

protocol.registerSchemesAsPrivileged([{ scheme: 'app', privileges: { standard: true, secure: true } }]);

/** The page gets its files from the app itself: /sdk/ is the library, the rest is this example. */
async function file(request: Request) {
  const path = decodeURIComponent(new URL(request.url).pathname), [root, name] = path.startsWith('/sdk/') ? [SDK, path.slice(4)] : path.endsWith('.js') ? [HERE, path] : [join(HERE, '../src'), path];
  const full = normalize(join(root, name));
  return full.startsWith(root + sep) ? net.fetch(pathToFileURL(full).href) : new Response(null, { status: 404 });
}

function open() {
  const window = new BrowserWindow({ width: 760, height: 780, webPreferences: { preload: join(HERE, 'preload.cjs') } });
  void window.loadURL(`${PAGE}page.html`);
}

if (!app.requestSingleInstanceLock()) app.quit();

void app.whenReady().then(() => {
  // 1. Start. Never waits for the network. The consent comes from the page, see page.ts.
  dwell = createDwell({
    folder: join(app.getPath('userData'), 'dwell'), url: process.env.DWELL_URL ?? 'http://localhost:4401', appKey: process.env.DWELL_KEY ?? 'app_example',
    version: app.getVersion(), language: app.getLocale(),
    controls: { defaults: { greeting: 'Field notes', export_button: true }, details: { edition: 'desktop' } },
  });
  protocol.handle('app', file);
  // Only our own page may use the client.
  ipcMain.handle('dwell', (event, method: unknown, args: unknown) => event.senderFrame?.url.startsWith(PAGE) ? dwell.call(method, args) : { error: 'Not from this page.' });
  // In a real app: the sign-in of your product, whose backend makes the token.
  ipcMain.handle('token', async () => (await fetch('http://localhost:4400/token?sub=7')).text());
  open();
  app.on('activate', () => { if (!BrowserWindow.getAllWindows().length) open(); });
});

// The library cannot see windows. One of ours has the focus: somebody uses the app.
app.on('browser-window-focus', () => dwell.setInUse(true));
app.on('browser-window-blur', () => setTimeout(() => { if (!BrowserWindow.getFocusedWindow()) dwell.setInUse(false); }, 100));
app.on('window-all-closed', () => { if (process.platform !== 'darwin') app.quit(); });
// The last attempt takes 2 seconds at most. What does not arrive waits for the next start.
app.on('before-quit', event => {
  if (ended || !dwell) return;
  event.preventDefault(); ended = true;
  void dwell.close().finally(() => app.quit());
});
