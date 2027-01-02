## 0.1.0-alpha.4 (2027-01-02)

- docs: notifications for new feedback
- feat(admin): charcoal background
- feat(admin): new look with colour in the data, a graph for each key number and app
- feat(admin): names of small countries, and a hint for development apps that count as live
- feat(admin): live average rating of each app
- feat(admin): set up Discord, ntfy or email for new feedback
- feat(server): tell the team about new feedback, average ratings and the names of small countries

## 0.1.0-alpha.3 (2026-12-30)

- fix(admin): the page title stays readable on a phone in development mode (#42)
- fix(admin): the development tag sits by the page title on a phone (#42)
- feat(admin): Dwell's logo in the tab for all apps (#44)
- fix(admin): copy controls between a development app and its live app (#42)
- feat(admin): show the device of each piece of feedback (#43)
- feat(server): feedback keeps the device it was written on (#43)
- feat(admin): the tab icon follows the chosen app (#44)
- feat(admin): development apps have their own section (#42)
- feat(mcp): tell agents to test with the development app (#42)
- feat(server): development apps, never counted with the live ones (#42)

## 0.1.0-alpha.2 (2026-12-26)

- feat(admin): setup for Copilot, Antigravity, Cursor and Codex on the AI agents screen (#37)
- feat(server): AI agents can connect a new app from start to end (#37)
- fix(server,android,web): revocation list in admin, a no needs no proof, own form keeps the page's look (#39, #40)
- fix(admin): say what blocking does, not more (#39)
- test(deploy): an app that wants proof blocks an Android build without it (#39)
- feat(admin): block unknown Android builds (#39)
- feat(android): prove the build with Key Attestation when asked (#39)
- feat(server): block Android builds that cannot prove they are listed (#39)
- feat(server): check Android Key Attestation chains (#39)
- fix(admin): the download button no longer looks disabled (#38)
- test(deploy): an unknown Android build is shown, not refused (#38)
- feat(admin): connect with dwell-services.json, list Android builds (#38)
- feat(server): Android builds of an app, warned about and never refused (#38)
- feat(rust,web,android): read dwell-services.json (#38)
- feat(server): dwell-services.json of an app (#38)
- feat(admin): AI agents screen in the settings (#37)
- feat(deploy): pass /mcp through nginx, document AI agents (#37)
- feat(server): MCP endpoint for AI agents at /mcp (#37)
- feat(server): tokens for AI agents (#37)
- fix(deploy): nginx starts on computers with 16 KB memory pages, like a Raspberry Pi 5 (#35) (#36)
- chore(release): rust,web (#32)

## 0.1.0-alpha.1 (2026-12-25)

- First release.
