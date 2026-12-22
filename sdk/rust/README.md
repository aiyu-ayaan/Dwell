# Dwell for Rust

MIT. For desktop programs, and for the Rust side of Tauri apps. It sends events, sign-ins and feedback to your Dwell server, and reads your remote controls.

> **Nothing is recorded before `set_consent(true)`.** Until a person agrees, Overview and Reports stay empty for them. That is on purpose and not a mistake. `identify` does nothing before that too, so **call `identify` again after consent**. Controls and feedback work without consent.

The library does not fail, does not block and does not need the network. When Dwell is down, events wait on the device.

## Install

Not on crates.io yet. It needs Rust 1.89 or newer and, to build the TLS library, a C compiler.

```toml
[dependencies]
dwell = { git = "https://github.com/aiyu-ayaan/Dwell" }
```

## Start

```rust
use dwell::{Config, Dwell, props};

let folder = "/the/folder/for/the/data/of/this/app";
let dwell = Dwell::start(Config::new("https://dwell.example.com", "app_...", env!("CARGO_PKG_VERSION"), folder));
```

Start it once and keep it. A clone is the same one and can go to any thread. The library makes a folder `dwell` in yours.

| Setting of `Config` | Meaning | Starts as |
| --- | --- | --- |
| `new(url, app_key, version, folder)` | `url` is `https`, or `http` to this computer. Use a domain you own, so that Dwell can move without an update of the app | |
| `.platform(…)` | `Platform::Desktop`, `Web` or `Android` | `Desktop` |
| `.language("pt-BR")` | For lines of controls. The library does not look it up | Empty |
| `.system("linux")` | `windows`, `macos`, `linux`, `android`, `ios` or `chromeos` | The system it was built for |
| `.system_version("10.0.22631")` | For lines of controls. The library does not look it up | Empty |
| `.controls(…)` | See [Controls](#controls) | |

## Consent

```rust
dwell.set_consent(true);   // the person agreed
dwell.set_consent(false);  // or not, or changed their mind
```

- The answer is remembered, so ask once and have a switch in your settings. `dwell.status().consent` says what counts now.
- **A no is a file of its own, `refused`.** It is there when `set_consent(false)` returns, however slow the disk is, so it also holds if the program is killed right after. Against a power cut the call waits for the disk too, but at most a second. If the file cannot be made, `status().problem` says so, and the no may then count only until the program ends.
- A no counts for every running process that uses the folder. Each one looks for the file before it sends anything, and then deletes what waits.
- **A yes counts only in the process where it was said.** It does not turn on another running process that has seen the no, because a file that is gone may also mean that somebody cleared the folder. A yes is remembered for the next start if the process that owns the folder says it. So if your app runs more than once at a time, call `set_consent(true)` in each process.
- What happens before a yes is not kept for later.
- A no deletes events and sign-in links that still wait on the device. It does not delete what the server already has.

## Events

```rust
dwell.track("document_exported", props! { "format" => "pdf", "pages" => 12 });
dwell.set_in_use(true);   // the window is in front
dwell.set_in_use(false);  // it is not, or there was no input for 5 minutes
```

- `track` returns at once. It hands the event to the thread of the library, which writes it to the disk right after. **A program that is killed in that moment loses its last events**, and nobody counts them. `close` and dropping the last clone wait for the disk.
- An event with an empty name, a name over 100 characters, more than 8 KB of fields, or fields nested more than 20 levels is not saved, and counts as `invalid`.
- Never put names, email addresses or passwords in fields.
- **Call `set_in_use`.** A library cannot see windows, and time of use is measured from it. It also keeps controls fresh. Without it a visit is only as long as the time between its events.
- Leaving and coming back within a second, as when the focus goes from one window to another, does not count as leaving. Back within 10 seconds is not a new `app_opened`.
- The library records `app_opened`, `app_active` (every 4 quiet minutes in use), `app_closed`, and `events_dropped` when events were lost.
- A visit ends after 30 minutes without events, also across a restart.

## Sign-in

```rust
dwell.identify(token);  // after a sign-in, at each start while signed in, and after a later consent
dwell.reset();          // at sign-out
```

`token` is a JWT from your backend, signed with the key for sign-ins of this app. The [contract](../../contract/README.md#say-who-signed-in) says how to make it. That key never goes into an app. Without the network the link waits. If the server refuses the token, `status().problem` says that a new one is needed.

## Controls

```rust
let on = dwell.config().bool("pdf_export", false);
let limit = dwell.config().whole_number("upload_limit_mb", 20);
let name = dwell.config().text("greeting", None);  // None: the value from `defaults`
```

Reads come from memory and never wait. A value of another type than you ask for gives the default.

```rust
use dwell::{Apply, ControlSettings};

let config = config.controls(ControlSettings {
    defaults: props! { "pdf_export" => false, "greeting" => "Hello" },
    details: props! { "plan" => "pro" },
    ..Default::default()
});
```

| Setting | Meaning | Starts as |
| --- | --- | --- |
| `defaults` | The values built into the app, in one place. A default given in a read comes first | Empty |
| `refresh_seconds` | How often to ask while in use. At least 60, or 10 with `debug` | 900 |
| `timeout_seconds` | For one request, 1 to 30 | 10 |
| `apply` | `NextStart`: new values wait for the next start or `apply()`. `AtOnce`: they count when they arrive | `NextStart` |
| `details` | What the app knows, for lines like "plan is pro". Up to 100 texts, numbers, true or false. Dwell does not store them | Empty |
| `debug` | Allows short times between questions | `false` |

| Function of `config()` | Does |
| --- | --- |
| `bool`, `text`, `number`, `whole_number`, `json` | Reads one value |
| `all()` | All values that count now, over `defaults` |
| `source(key)` | `Server`, `Default` or `None` |
| `refresh(wait)` | Asks now and waits so long for the answer: `Changed`, `Same`, `Waiting` or `Failed`. At most once in 10 seconds. Call it away from the interface, or with `Duration::ZERO` |
| `apply()` | New values count from now on. Says whether one changed |
| `on_change(listener)` | Tells which keys changed. Returns a function that stops it |
| `info()` | Last answer, last problem, and whether new values wait |

`dwell.set_details(props! { … })` replaces the details later, for example after an upgrade to another plan, and asks again. Values are public, so never put a secret there.

## Feedback

```rust
use dwell::FeedbackKind;

let good = dwell.feedback(FeedbackKind::Problem, None, "The export stops at page 12.");
```

`false` means it was not valid: a rating needs a score from 1 to 5, the others a text, and a text has at most 5,000 characters. It is sent before events, also after a restart. There is no ready dialog for Rust, because there is no common toolkit. In Tauri, use the dialog of the web library.

## The end of the app

```rust
dwell.close(std::time::Duration::from_secs(2));
```

It tries to send what waits, at most so long. The rest is sent at the next start. Without `close`, dropping the last clone writes everything to the disk. `std::process::exit` does neither, so call `close` before it.

## Tauri

The Rust side owns everything, so all windows are one install. Pages use the bridge of the web library, which needs one command:

```rust
#[tauri::command(async)]
fn dwell(state: tauri::State<'_, dwell::Dwell>, method: String, args: dwell::Value) -> Result<dwell::Value, String> {
    state.call(&method, args)
}
```

`(async)` matters: `config.refresh` waits for the server, and must not do so on the main thread.

```rust
use tauri::Manager;

tauri::Builder::default()
    .setup(|app| {
        let config = dwell::Config::new("https://dwell.example.com", "app_...", app.package_info().version.to_string(), app.path().app_data_dir()?);
        app.manage(dwell::Dwell::start(config));
        Ok(())
    })
    .on_window_event(|window, event| if let tauri::WindowEvent::Focused(_) = event {
        // Any window: the focus may only go from one to another.
        let in_use = window.app_handle().webview_windows().values().any(|w| w.is_focused().unwrap_or(false));
        window.state::<dwell::Dwell>().set_in_use(in_use);
    })
    .invoke_handler(tauri::generate_handler![dwell])
    .build(tauri::generate_context!())?
    .run(|app, event| if let tauri::RunEvent::Exit = event {
        app.state::<dwell::Dwell>().close(std::time::Duration::from_secs(2));
    });
```

```ts
import { invoke } from '@tauri-apps/api/core';
import { connectDwell } from 'dwell-sdk/bridge';

const dwell = await connectDwell((method, args) => invoke('dwell', { method, args }));
```

This part was not yet tried in a real Tauri app. A page can call everything here, so load only your own pages in such a window.

## Status

`dwell.status()` is for a debug screen: `consent`, `waiting` events, `messages` (sign-in links and feedback that wait), `dropped` by reason (`full`, `refused`, `invalid`), `last_sent`, `problem`, and `saved`, which is false when the storage cannot be used. It can lag a moment behind the last call.

## What is kept where

In the folder `dwell`, readable for whoever can read that folder:

| File | Holds |
| --- | --- |
| `events` | Waiting events, at most 50 MB. If it is full, the oldest go and are counted. An event leaves only after a receipt from Dwell |
| `state.json` | Random IDs of install, visitor and visit, the consent, the ID of the signed-in person, waiting sign-in links and feedback, and the last controls |
| `refused` | Empty. It is there as long as the last answer about consent is no |
| `lock` | Held by the one process that owns the folder. A second one works from memory with the same install |

## Example

[`examples/desktop.rs`](examples/desktop.rs) is a small program that uses all of this against a real server:

```sh
DWELL_URL=http://localhost:18080 DWELL_KEY=app_... cargo run -p dwell --example desktop -- /tmp/my-app
```
