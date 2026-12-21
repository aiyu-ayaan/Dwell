import { defineConfig } from 'astro/config';
import svelte from '@astrojs/svelte';
import type { AstroIntegration } from 'astro';

const SERVER = process.env.DWELL_ADMIN ?? 'http://127.0.0.1:18081';
/** While developing, Astro serves the pages. The server still decides who may see which, so sign-up, sign-in and closed pages lead to the same place as in the product. */
const doors: AstroIntegration = {
  name: 'dwell-doors',
  hooks: { 'astro:server:setup': ({ server }) => {
    server.middlewares.use(async (request, response, next) => {
      if (request.method !== 'GET' || !request.headers.accept?.includes('text/html')) return next();
      try {
        const answer = await fetch(SERVER + request.url, { redirect: 'manual', headers: { cookie: request.headers.cookie ?? '' } }), to = answer.headers.get('location');
        if (to?.startsWith('/') && answer.status === 303) return response.writeHead(303, { location: to, 'cache-control': 'no-store' }).end();
      } catch { /* The server is still starting. The page itself says when it cannot reach it. */ }
      next();
    });
  } },
};

export default defineConfig({
  devToolbar: { enabled: false },
  integrations: [svelte(), doors],
  // The icon of an app may be a link, so pictures can come from any https address.
  // Only scripts and styles from this build run. The server adds the rule against frames, which must be a header.
  security: { csp: { directives: ["default-src 'self'", "img-src 'self' data: https:", "object-src 'none'", "base-uri 'none'", "form-action 'self'"] } },
  // Another port would not work: the server accepts changes only from the address it knows.
  vite: {
    optimizeDeps: { exclude: ['astro:toolbar:internal'] },
    server: { strictPort: true, proxy: { '/api': SERVER, '/v1': process.env.DWELL_INTAKE ?? 'http://127.0.0.1:18080' } },
  },
});
