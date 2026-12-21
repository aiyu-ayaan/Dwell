# Mockups

The admin app with invented data. Open `index.html` in a browser, nothing to install. The pages show the design and are not a base for the product.

| Page | Shows |
| --- | --- |
| `index.html` | Overview: what happens now, people, all apps or one |
| `analytics.html` | Reports: what people do, who comes back, where they stop, versions, time |
| `platforms.html` | Devices: web, desktop and Android together |
| `places.html` | World map, countries and cities |
| `users.html`, `user.html` | People, and one person |
| `config.html` | Controls: side by side for all apps, or one app to change |
| `add.html` | Add an app and connect it |

Feedback, Messages, Website visitors, App store, Connected services and Settings are not designed yet. Their links say so.

The switcher at the top left chooses one app or all of them. The switch at the bottom right shows a page while loading, empty, failed, with late numbers, or without a live connection. Apps you add stay in this browser until you choose "Reset the mockup".

`data.js` holds the invented data, `mock.js` the frame and charts, `world.js` the map, made by `tools/build-map.mjs`.

`check.html` opens every page at 1440 and 390 pixels and checks that numbers agree, contrast, control sizes, everyday words, filters, keyboard, dialogs and live updates. It takes about 25 seconds and needs a local server: `python3 -m http.server 18090 --bind 127.0.0.1`.

Fonts: Mona Sans and Atkinson Hyperlegible Mono, SIL Open Font License, see `fonts/`. Map: Natural Earth, public domain, through world-atlas, ISC, see `map/`. "IP Geolocation by DB-IP" on the Places page is the credit the real product will need; the numbers there are invented.
