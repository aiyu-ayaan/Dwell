//! A small desktop program without a window: each command is something a person does in an app.
//!
//! ```text
//! DWELL_URL=http://localhost:18080 DWELL_KEY=app_... cargo run -p dwell --example desktop -- <folder> [commands]
//! ```
//!
//! Commands: no, yes, export, signin, signout, controls, feedback, status. Without commands it asks for them in a
//! terminal, and otherwise does the tour below. `signin` needs a token of your backend in DWELL_TOKEN.
//!
//! Nothing is recorded before somebody says yes. Until then Overview and Reports stay empty for this person.
use dwell::{Apply, Config, ControlSettings, Dwell, FeedbackKind, props};
use std::io::{IsTerminal, Write};
use std::time::Duration;

/// The order in which an app usually meets these.
const TOUR: &str = "export no export signin yes export export signout export controls feedback status";

struct App {
    dwell: Dwell,
    /// The token of the person who is signed in. A real app gets it from its own backend after the sign-in.
    signed_in: Option<String>,
}

fn main() {
    let env = |name| std::env::var(name).unwrap_or_else(|_| panic!("{name} is needed, see the top of this file"));
    let mut args = std::env::args().skip(1);
    // A real app takes the folder that the system gives it for its data.
    let folder = args.next().expect("the first argument is a folder for the data of this app");
    let given: Vec<String> = args.collect();

    // 1. Start, once, before the first window. It never waits for the network and never fails.
    let controls = ControlSettings {
        // The values built into the app. They count until the server has answered once, and when a control is deleted.
        defaults: props! { "pdf_export" => true, "upload_limit_mb" => 20, "greeting" => "Hello" },
        refresh_seconds: 300,
        timeout_seconds: 5,
        // New values wait for `apply()` or the next start, so nothing changes under somebody's hands.
        apply: Apply::NextStart,
        // What this app knows, for lines like "plan is pro".
        details: props! { "plan" => "pro" },
        debug: cfg!(debug_assertions),
    };
    let language = std::env::var("LANG").unwrap_or_default();
    let config = Config::new(env("DWELL_URL"), env("DWELL_KEY"), env!("CARGO_PKG_VERSION"), folder).language(language.split('.').next().unwrap_or("")).controls(controls);
    let dwell = Dwell::start(config);
    // Call `stop()` when the part of the app that listens is closed.
    let stop = dwell.config().on_change(|keys| println!("  new values count for {}", keys.join(", ")));
    // The window is in front. An app with windows says this when it gets or loses the focus, and after 5 minutes without input.
    dwell.set_in_use(true);

    let mut app = App { dwell, signed_in: None };
    if !given.is_empty() {
        for command in &given { app.run(command) }
    } else if !std::io::stdin().is_terminal() {
        for command in TOUR.split(' ') { app.run(command) }
    } else {
        if !app.dwell.status().consent { println!("May this app record how it is used, without your name? Write yes or no.") }
        println!("Also: export, signin, signout, controls, feedback, status, quit");
        loop {
            print!("> ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            if !matches!(std::io::stdin().read_line(&mut line), Ok(1..)) || line.trim() == "quit" { break }
            app.run(line.trim());
        }
    }

    // The last thing before the end. What cannot be sent now is sent at the next start.
    stop();
    app.dwell.close(Duration::from_secs(5));
    println!("at the end");
    app.status();
}

impl App {
    fn run(&mut self, command: &str) {
        println!("{command}");
        let dwell = &self.dwell;
        match command {
            // 2. Consent. The answer is remembered, so an app asks once and has a switch in its settings.
            "yes" => {
                dwell.set_consent(true);
                // Signing in before the yes did nothing, so it is said again.
                if let Some(token) = &self.signed_in { dwell.identify(token) }
            }
            // Also when somebody changes their mind: events and links that still wait are deleted.
            "no" => dwell.set_consent(false),

            // 3. Something a person did. Without a yes this does nothing.
            "export" => dwell.track("document_exported", props! { "format" => "pdf", "pages" => 12 }),

            // 4. After a sign-in, and at each start while somebody is signed in. One person on several devices counts once.
            "signin" => match std::env::var("DWELL_TOKEN") {
                Ok(token) => { dwell.identify(&token); self.signed_in = Some(token) }
                Err(_) => println!("  no DWELL_TOKEN, so nobody signs in"),
            },
            // 5. The next person at this computer is somebody else.
            "signout" => { dwell.reset(); self.signed_in = None }

            // 6. Controls. Reading never waits. They work without consent.
            "controls" => {
                // An app does not need this: it asks at the start and every `refresh_seconds`. This is for a button "Look for changes".
                println!("  asked now: {:?}", dwell.config().refresh(Duration::from_secs(5)));
                // A quiet moment, for example when the start page opens.
                dwell.config().apply();
                let c = dwell.config();
                println!("  pdf_export {} from {:?}", c.bool("pdf_export", None), c.source("pdf_export"));
                println!("  upload_limit_mb {}, greeting {:?}", c.whole_number("upload_limit_mb", None), c.text("greeting", None));
                println!("  a default given in the read: {}", c.number("not_made_yet", 1.5));
                println!("  {:?}", c.info());
            }

            // 7. Feedback, from a form of the app. It works without consent and offline.
            "feedback" => {
                let good = dwell.feedback(FeedbackKind::Rating, Some(4), "The export is quick.");
                println!("  {}", if good { "Thank you. Your text is on its way." } else { "A rating needs one to five stars." });
            }

            // 8. For a debug screen.
            "status" => self.status(),
            _ => println!("  unknown"),
        }
    }

    fn status(&self) { println!("  {:?}", self.dwell.status()) }
}
