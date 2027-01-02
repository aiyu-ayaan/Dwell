# Design system

What the admin app is built from. The values live in `admin/src/styles/global.css`, and that file wins. The reasons behind the look are in [03-features-and-design.md](03-features-and-design.md#visual-direction).

## Tokens

| Group | Names | Use |
| --- | --- | --- |
| Surfaces | `--page`, `--rail`, `--well`, `--panel`, `--raised`, `--hover` | Page, menu, sunken part, card, lifted, pressed. Charcoal in the dark theme, neutral light grey in the light one |
| Lines | `--hair`, `--line`, `--field` | Between parts, around parts, around fields |
| Text | `--ink`, `--soft`, `--on-colour` | Text, second text, text on a colour |
| Main action | `--accent`, `--accent-hover`, `--on-accent` | Main button and focus, green. Nothing else |
| Data | `--blue`, `--teal`, `--cyan`, `--green`, `--rose`, `--amber`, `--orange`, `--slate` | One for each page, see below |
| Chosen | `--chosen`, `--wall`, `--on-wall` | Chosen tab or row; the same with a tint of the page's colour, and the text on it |
| Stars | `--star` | Only ratings |
| Meaning | `--good`, `--warn`, `--bad`, `--danger`, each notice with a line and a panel | Always with a word or an icon |
| Platforms | `--web`, `--desktop`, `--android` | Only for platforms |
| Apps | `--app1` to `--app6` | Only for apps, in turn |
| Map | `--none`, `--few`, `--many-from`, `--many` | Shares, in the colour of the page |
| QR code | `--qr-paper`, `--qr-dots` | Dark on light in both themes, because phones read nothing else |
| Weight | 400, `--label` 560, `--title` 640 | Text, label, title. No others |
| Corners | `--radius` 12, `--radius-s` 8, `--radius-xs` 6 pixels | Card, control, part of a control |
| Shadow | `--shadow` | Only for what floats |

- **Gaps:** .25, .5, .75, 1, 1.25 and 1.75 rem.
- **Type:** .75 rem is the smallest. .8125 for second text, .9375 for text, 1.0625 for a card title, 1.625 for a page title.
- **Equal-width digits** only in tables and clocks. Elsewhere Mona Sans keeps its own digits.
- **No purple.** The frame is calm and the colour is in the data.
- **The colour of a page** is `--x`. `data-room` on the frame and on a menu item sets it: Overview blue, reports teal, devices cyan, places green, people rose, controls amber, feedback orange, settings and the rest slate. Numbers, bars, lines, the map and the sign in the menu use `--x`. Platforms and apps keep their own colours on every page.
- **Everyone** in a chart is ink, next to coloured lines.
- **A new colour** gets a token first. No hex values in components.

## Parts to use again

`Shell` (frame), `Settings` (its categories), `Load` (waiting, failing, fresh numbers), `Blank` (nothing here yet), `Confirm` (before a loss), `Bars`, `Heat`, `Chart`, `Plat`, `AppTag`, `Secret`, `CodeInput` (a code from the app or a recovery code), `Trend` (a small line with a filled area, in a row or under a key number), `Ratings` (average, number of each score, platforms, apps), `Stars`, `Channels` (where the team hears about new feedback), `Counted` (“How is this counted?”, the definitions of the numbers in a card, folded). A table to sort is `.hits`. A list with details beside it is `.split` with `.keys`. Many things of one kind are one `.card.rows` with a line between them, never a card for each. Deleting from such a row is `.button.quiet.danger`: red only when pointed at. `.reach` compares the three platforms. A page of reports gives `Shell` the property `filters`, and gets the filter by a custom field (`FieldFilter`) in its head and its address.

Classes in `global.css` count for every page. Search for a name before using it for something new: `.bar`, `.count`, `.live`, `.share`, `.rows` and `.lane` are taken.

## Moving between pages

`App.svelte` changes only the content, so the menu stays and known numbers show at once. Each address still has its own file in `src/pages`. A new page needs that file and a line in `PAGES`. A page with a change that is not saved sets `unsaved`, and links then stop with a note.

## Audit on 2026-12-21

A judgement by the assistant that did the work, not a user test. Contrast was calculated from the tokens.

| Part | Before | Found | Done |
| --- | --- | --- | --- |
| Colour | 6 | 15 loose hex values beside the tokens | Tokens |
| Type | 6 | 10 weights that nobody can tell apart; 11 px text | 3 weights; 12 px is the smallest |
| Spacing | 5 | More than 30 different gaps | 6 steps. Padding is not cleaned up yet |
| Components | 8 | The same parts everywhere | |
| Small screens | 8 | No sideways scrolling at 390 pixels | |
| Dark mode | 7 | Dark only, on purpose | |
| Motion | 9 | None that nobody started | |
| Accessibility | 8 | Text at 4.5:1 or more on cards, except for app colours, which are only fills | |
| Density | 8 | Long value lists | Ten first, the rest on request |
| Polish | 5 | Every menu item loaded the whole page again | Changes in place, no jump from the scroll bar |

## Audit on 2026-12-22

Made in the browser with the demo data, in dark and light, at full width and at 390 pixels. Not a user test.

| Part | Found | Done |
| --- | --- | --- |
| Overview | Broke when two apps have the same name | A line is known by its place, name and colour |
| Apps | Violet for every third app | Pale blue, further from the blue of web |
| Feedback, Settings | A card for each row, each with a red Delete | One list with lines, quiet Delete |
| Devices | Three numbers in a corner | One bar for each platform |
| Right now | The number stuck to its words | Space, and a larger number |
| Account | The email address twice when there is no name | Once |
| Settings on a phone | Categories on top of each other | They scroll sideways |

No sign of a generic template: no gradients as decoration, no glass, no glow.

## New look on 2027-01-02

The owner found the grey look boring. A first try with illustrations, pastel headers and a round font was too much like a cartoon. What stayed is a calm charcoal frame with the colour in the data, and the owner confirmed it on 2027-01-02.

| Part | Now |
| --- | --- |
| Menu | One list with words and signs, a drawer on phones |
| Overview | Four key numbers as tabs, each with its own colour, small graph and change. The chart below shows the chosen one. “Right now” stands beside it |
| Apps | A graph day by day for each app, in the colour of the app |
| Heat table, map | Steps of the page's colour instead of greys |

Checked: contrast of text calculated from the tokens in both themes, and 23 page addresses at 390, 820 and 1440 pixels. It was not tested with users.
