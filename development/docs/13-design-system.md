# Design system

What the admin app is built from. The values live in `admin/src/styles/global.css`, and that file wins. The reasons behind the look are in [03-features-and-design.md](03-features-and-design.md#visual-direction).

## Tokens

| Group | Names | Use |
| --- | --- | --- |
| Surfaces | `--page`, `--panel`, `--raised`, `--hover` | Page, card, selected or lifted, pressed |
| Lines | `--hair`, `--line`, `--field` | Between parts, around parts, around fields |
| Text | `--ink`, `--soft`, `--on-colour` | Text, second text, text on a colour |
| Meaning | `--good`, `--warn`, `--bad`, `--danger`, each notice with a line and a panel | Always with a word or an icon |
| Platforms | `--web`, `--desktop`, `--android` | Only for platforms |
| Apps | `--app1`, `--app2`, `--app3` | Only for apps |
| Map | `--none`, `--few`, `--many` | Shares, never a platform |
| Weight | 400, `--label` 560, `--title` 640 | Text, label, title. No others |
| Corners | `--radius`, `--radius-s`, `--radius-xs` | Card, control, part of a control |
| Shadow | `--shadow` | Only for what floats |

- **Gaps:** .25, .5, .75, 1, 1.25 and 1.75 rem.
- **Type:** .75 rem is the smallest. .8125 for second text, .9375 for text, 1 for a card title, 1.5 for a page title.
- **A new colour** gets a token first. No hex values in components.

## Parts to use again

`Shell` (frame), `Settings` (its categories), `Load` (waiting, failing, fresh numbers), `Blank` (nothing here yet), `Confirm` (before a loss), `Bars`, `Heat`, `Chart`, `Plat`, `AppTag`, `Secret`, `Trend` (a small line in a row). A table to sort is `.hits`. A list with details beside it is `.split` with `.keys`.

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

No sign of a generic template: no gradients as decoration, no glass, no glow.
