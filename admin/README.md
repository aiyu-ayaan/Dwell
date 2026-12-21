# Admin app

AGPL-3.0-only. Astro, Svelte 5 and TypeScript. The design is in [../development/mockups](../development/mockups).

The Rust `admin` service serves the built files from `ADMIN_FILES` and sends everybody without a session to the sign-in page, so a new page is protected without doing anything. Only `/sign-in`, `/invite` and the scripts and fonts are open.

```sh
export PNPM_CONFIG_VIRTUAL_STORE_DIR=~/.cache/dwell-admin   # only when the repository is on NTFS: Astro uses names with ":"
pnpm install
pnpm test && pnpm build     # to dist/
```

To see changes while you type, run `pnpm dev` in the repository root and open https://localhost:8443.
