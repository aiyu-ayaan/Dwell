# Admin app

AGPL-3.0-only. Astro, Svelte 5 and TypeScript. The design is in [../development/mockups](../development/mockups).

Built so far: sign-in, invite, and a first page with your apps. The Rust `admin` service serves the built files from `ADMIN_FILES` and sends everybody without a session to the sign-in page, so a new page is protected without doing anything. Only `/sign-in`, `/invite` and the scripts and fonts are open.

```sh
export PNPM_CONFIG_VIRTUAL_STORE_DIR=~/.cache/dwell-admin   # only when the repository is on NTFS: Astro uses names with ":"
pnpm install
pnpm test && pnpm build     # to dist/
DWELL_PUBLIC_URL=http://localhost:4321 DWELL_SECRET_KEY=$(openssl rand -base64 32) cargo run -p dwell-server -- admin
pnpm dev                    # http://localhost:4321, sends /api to that service. It does not guard pages
```
