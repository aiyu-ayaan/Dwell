# Controls

A control has a `key` for developers (starts with a letter, only a-z, 0-9 and _), a `kind` (`switch`, `number`, `text`, `json`) that never changes, and a setting. The server applies the rules; apps get final values.

## The setting

| Field | Meaning |
|---|---|
| `name` | What the team calls it, up to 100 characters. Required |
| `value` | For everybody no rule fits. Its type follows `kind`. Required |
| `about`, `unit` | A description up to 300 characters, a unit up to 20 |
| `rules` | Up to 50. The first that fits wins |
| `off` | Only for `switch`: off for everyone, whatever the rules say |
| `built_in` | Everybody without a rule uses the value built into the app |
| `share_group` | Controls with the same word give their shares to the same people |

## A rule

Every condition that is given has to fit. `percent` (0 to 100, up to 4 decimals) and `value` are required.

| Field | Meaning |
|---|---|
| `platforms` | `web`, `desktop`, `android`. Empty: all |
| `from`, `below` | App versions: this or newer, only before this. Numbers and dots |
| `countries` | Two letters each |
| `languages` | `pt` also fits `pt-BR` |
| `systems` | `windows`, `macos`, `linux`, `android`, `ios`, `chromeos` |
| `system_from`, `system_below` | Versions of the system |
| `starts`, `ends` | RFC 3339 times, by the server's clock |
| `details` | `[{ "name": "plan", "how": "is", "values": ["pro"] }]`; `how` is `is`, `contains`, `from` or `below` |
| `percent` | Share of the people the rest fits |
| `value`, `built_in` | What they get; `built_in` sends nothing |

## Changing one

`change_control` replaces the whole setting. Take it from `list_controls`, change what you need, and send all of it with its `version`. A conflict means somebody else was faster: read again. `preview_control` shows how many devices would get which value and saves nothing. Use it before a change.
