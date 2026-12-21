import { defineConfig } from 'astro/config';
import svelte from '@astrojs/svelte';

export default defineConfig({
  integrations: [svelte()],
  // The icon of an app may be a link, so pictures can come from any https address.
  // Only scripts and styles from this build run. The server adds the rule against frames, which must be a header.
  security: { csp: { directives: ["default-src 'self'", "img-src 'self' data: https:", "object-src 'none'", "base-uri 'none'", "form-action 'self'"] } },
  vite: { server: { proxy: { '/api': 'http://127.0.0.1:18081' } } },
});
