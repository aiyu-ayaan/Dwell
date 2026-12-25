// pnpm example: the website on http://localhost:4400/example/website/ and a small stand-in for Dwell on port 4401.
// With a real Dwell: http://localhost:4400/example/website/?url=http://127.0.0.1:18080&key=app_...
// SIGN_IN_KEY is the key for sign-ins of the app, as the admin app shows it. In a real product only the backend has it.
import { createHmac } from 'node:crypto';
import { type IncomingMessage } from 'node:http';
import { files, listen } from './files.ts';

const KEY = process.env.SIGN_IN_KEY ?? 'only-for-the-stand-in', WEEK = 7 * 86_400;
const part = (value: object) => Buffer.from(JSON.stringify(value)).toString('base64url');

/** What a company's backend does after a sign-in: says who it is, for a limited time, and signs that. */
function signed(sub: string) {
  const text = `${part({ alg: 'HS256', typ: 'JWT' })}.${part({ sub, exp: Math.floor(Date.now() / 1000) + WEEK })}`;
  return `${text}.${createHmac('sha256', KEY).update(text).digest('base64url')}`;
}

await listen(4400, (request, response) => {
  const { pathname, searchParams } = new URL(request.url!, 'http://localhost');
  if (pathname === '/') response.writeHead(302, { location: '/example/website/' }).end();
  else if (pathname === '/token') response.end(signed(searchParams.get('sub') ?? '7'));
  else files(request, response);
});

// The stand-in keeps everything in memory. Open http://localhost:4401 to see what arrived, /down and /up to end and start it.
const events = new Map<string, object>(), links: object[] = [], feedback = new Map<string, object>();
let down = false, requests = 0;
const values = { greeting: 'Notes from the field', note_limit: 8, export_button: true };

async function read(request: IncomingMessage) { let text = ''; for await (const chunk of request) text += chunk; return JSON.parse(text); }

await listen(4401, async (request, response) => {
  const say = (body: object, status = 200) => response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(body, null, request.method === 'GET' ? 2 : 0));
  if (request.method === 'GET') {
    if (request.url === '/down' || request.url === '/up') down = request.url === '/down';
    return say({ down, requests, events: [...events.values()], links, feedback: [...feedback.values()] });
  }
  if (down) return void request.socket.destroy();
  for (const [name, value] of [['origin', '*'], ['headers', 'content-type,if-none-match,x-app-key'], ['methods', 'POST'], ['max-age', '3600']]) response.setHeader(name === 'max-age' ? 'access-control-max-age' : `access-control-allow-${name}`, value!);
  response.setHeader('access-control-expose-headers', 'etag,retry-after');
  if (request.method === 'OPTIONS') return void response.end();
  requests++;
  const body = await read(request);
  if (request.url === '/v1/batch') {
    for (const event of body.events) events.set(event.event_id, event);
    return say({ batch: body.batch, accepted: body.events.length, refused: [] });
  }
  if (request.url === '/v1/consent') return say({ install: body.install, refused_purposes: [] });
  if (request.url === '/v1/identify') { links.push({ visitor: body.visitor }); return say({ visitor: body.visitor }); }
  if (request.url === '/v1/feedback') { feedback.set(body.id, body); return say({ id: body.id }); }
  if (request.headers['if-none-match'] === '"1"') return void response.writeHead(304).end();
  response.setHeader('etag', '"1"');
  say({ values });
});

console.log('Website:  http://localhost:4400/example/website/\nStand-in: http://localhost:4401');
