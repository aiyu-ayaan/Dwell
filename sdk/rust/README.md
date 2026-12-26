# Dwell for Rust

MIT. For desktop programs, and for the Rust side of Tauri apps. It sends events, sign-ins and feedback to your Dwell server, and reads your remote controls.

> **Nothing is recorded before `set_consent(true)`.** Until a person agrees, Overview and Reports stay empty for them. That is on purpose and not a mistake. `identify` does nothing before that too, so **call `identify` again after consent**. Controls and feedback work without consent.

The library does not fail, does not block and does not need the network. When Dwell is down, events wait on the device.

**Update the Dwell server before the app.** A server without `/v1/consent` answers this library's choice about consent with an error. The choice goes first, so everything else waits until the server is updated.

## Install

It needs Rust 1.89 or newer and, to build the TLS library, a C compiler.

```toml
[dependencies]
dwell = "0.1.0-alpha.1"
```

## Start

```rust
use dwell::{Config, Dwell, props};

let folder = "/the/folder/for/the/data/of/this/app";
let dwell = Dwell::start(Config::new("https://dwell.example.com", "app_...", env!("CARGO_PKG_VERSION"), folder));
```

Start it once and keep it. A clone is the same one and can go to any thread. The library makes a folder `dwell` in yours.

Or with the `dwell-services.json` that the admin app gives for your app, saved beside `Cargo.toml`:

```rust
let dwell = Dwell::start(Config::from_file(include_str!("../dwell-services.json"), env!("CARGO_PKG_VERSION"), folder));
```

| Setting of `Config` | Meaning | Starts as |
| --- | --- | --- |
| `new(url, app_key, version, folder)` | `url` is `https`, or `http` to this computer. Use a domain you own, so that Dwell can move without an update of the app | |
| `.platform(…)` | `Platform::Desktop`, `Web` or `Android` | `Desktop` |
| `.language("pt-BR")` | For lines of controls. The library does not look it up | Empty |
| `.system("linux")` | `windows`, `macos`, `linux`, `android`, `ios` or `chromeos` | The system it was built for |
| `.system_version("10.0.22631")` | For lines of controls. The library does not look it up | Empty |
| `.controls(…)` | See [Controls](#controls) | |
| `.login(…)` | Who is signed in, see [Sign-in](#sign-in) | Nobody |

## Consent

```rust
dwell.set_consent(true);   // the person agreed
dwell.set_consent(false);  // or not, or changed their mind
```

- The answer is remembered, so ask once and have a switch in your settings. `dwell.status().consent` says what counts now.
- **A no is a file of its own, `refused`.** It says no when `set_consent(false)` returns, however slow the disk is, so it also holds if the program is killed right after. Against a power cut the call waits for the disk too, but at most a second. If the file cannot be written, `status().problem` says so, and the no may then count only until the program ends.
- The answer counts for every process that uses the folder. Each one looks at the file before it sends anything, and after each call. So the first event in another process right after a yes can be missing. The file remembers the last no even after a yes, so every process still deletes what waited before that no.
- **A request that is already on its way cannot be called back.** What it carries may still arrive after a no.
- **The server gets the choice too**, as soon as it can be reached. A no of somebody who is signed in counts on all their devices. The yes counts only here.
- `status().refused_elsewhere` says that the person said no on another device. Nothing is recorded here then either. You may ask again: `set_consent(true)` counts from that moment.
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

Give the library a way to ask your login, once. It then notices every sign-in and sign-out by itself.

```rust
use dwell::Login;

let config = config.login(move |fresh| match account.id_token(fresh) {
    Ok(Some(token)) => Login::Token(token),
    Ok(None) => Login::Nobody,
    Err(_) => Login::Unknown,  // offline or not ready. Never say Nobody here, or somebody is signed out
});
dwell.login_changed();  // best after each sign-in and sign-out, so that it looks at once
```

- The token is the **ID token** of your login service (OpenID Connect: Firebase Authentication, Auth0, Keycloak and others), not the access token. Choose the service in Dwell under the settings of the app. Or it is a JWT that your backend signs, see the [contract](../../contract/README.md#say-who-signed-in).
- `fresh` is `true` when the server found the token too old. Get a new one then, not the saved one.
- The function runs on a thread of its own, so it may use the network. After 10 seconds its answer counts as `Unknown`.
- It is asked at the start, when the app comes to the front (`set_in_use`), after a yes, every 5 minutes in use, and after `login_changed`. Never without consent.
- Until the library notices a sign-out, what happens belongs to the person before. `login_changed` makes that gap as short as it can be.
- If the server refuses somebody, `status().problem` says so, and that person is tried again at the next start or sign-in. Tokens are in no log and not in `status`.

If the library cannot ask your login, tell it instead: `dwell.login_says(Login::Token(token))` at the start and after each change, `Login::Nobody` after a sign-out, and a new token when `status().needs_token` is true.

### Without a login to ask

```rust
dwell.identify(token);  // after a sign-in, at each start while signed in, and after a later consent
dwell.reset();          // at sign-out
```

With a login these two do nothing, and `status().problem` says so.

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
| `refused` | The last answer about consent, and a random ID of the last no. An empty or damaged one is a no |
| `lock` | Held by the one process that owns the folder. A second one works from memory with the same install |

## Example

[`examples/desktop.rs`](examples/desktop.rs) is a small program that uses all of this against a real server:

```sh
DWELL_URL=http://localhost:18080 DWELL_KEY=app_... cargo run -p dwell --example desktop -- /tmp/my-app
```
