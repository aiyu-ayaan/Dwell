# Mockups

Three screens of the admin app with invented data: Overview (`index.html`), one person (`user.html`) and Config (`config.html`). Open a file in a browser, nothing to install. They show the design and are not a base for the product.

The switch at the bottom right shows each screen while loading, empty, failed, or with a late import.

`check.html` tests all screens at 1440 and 390 pixels: contrast, control sizes, filters, keyboard and dialogs. It needs a local server: `python3 -m http.server 18090 --bind 127.0.0.1`.

Fonts: Mona Sans and Atkinson Hyperlegible Mono, SIL Open Font License, see `fonts/`.
