// Serves this package to a browser. Node takes the types out of a .ts file on the way, so nothing has to be built.
import { readFile } from 'node:fs/promises';
import { type RequestListener, createServer } from 'node:http';
import { stripTypeScriptTypes } from 'node:module';
import { fileURLToPath } from 'node:url';

export const ROOT = new URL('..', import.meta.url);
// The strictest policy that the library and its dialog work under. `connect-src` is open only because the address of Dwell comes from the address bar.
const POLICY = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src *; frame-src 'self'; base-uri 'none'; form-action 'none'";
const KINDS: Record<string, string> = { html: 'text/html', css: 'text/css', ts: 'text/javascript' };

export async function listen(port: number, answer: RequestListener) {
  const server = createServer(answer);
  await new Promise<void>((good, bad) => server.once('error', bad).listen(port, '127.0.0.1', good));
  return server;
}

export const files: RequestListener = async (request, response) => {
  const { pathname } = new URL(request.url!, 'http://localhost'), path = fileURLToPath(new URL(`.${pathname.endsWith('/') ? `${pathname}index.html` : pathname}`, ROOT)), kind = KINDS[path.split('.').pop()!];
  try {
    if (!kind || !path.startsWith(fileURLToPath(ROOT))) throw new Error('not here');
    const text = await readFile(path, 'utf8');
    response.writeHead(200, { 'content-type': `${kind}; charset=utf-8`, 'content-security-policy': POLICY, 'cache-control': 'no-store' }).end(kind === KINDS.ts ? stripTypeScriptTypes(text) : text);
  } catch { response.writeHead(404).end(); }
};
