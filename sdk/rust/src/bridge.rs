//! Calls from a page, for example in Tauri. The names are those of the TypeScript library.
use crate::{Dwell, Login, Props, check};
use serde_json::{Value, json};
use std::time::Duration;

impl Dwell {
    /// Answers one call of a page. `args` is the list of arguments. A wrong call gives an error text and never a panic.
    /// `config.refresh` waits for the server, so run this away from the interface.
    pub fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        if check::deeper(std::iter::once(&args), 128) { check::discard(args); return Err(format!("{method} has arguments with too many levels")) }
        let arg = |i: usize| args.get(i).unwrap_or(&Value::Null);
        let wrong = |what: &str| format!("{method} needs {what}");
        let yes_or_no = || arg(0).as_bool().ok_or_else(|| wrong("true or false"));
        let text = |i: usize, what: &str| arg(i).as_str().ok_or_else(|| wrong(what));
        let group = |i: usize| match arg(i) { Value::Null => Ok(Props::new()), Value::Object(o) => Ok(o.clone()), _ => Err(wrong("an object with fields")) };
        match method {
            "setConsent" => self.set_consent(yes_or_no()?),
            "track" => self.track(text(0, "a name")?, group(1)?),
            "identify" => self.identify(text(0, "a token")?),
            "reset" => self.reset(),
            "login" => self.login_says(match (arg(0)["says"].as_str(), arg(0)["token"].as_str()) {
                (Some("token"), Some(token)) => Login::Token(token.into()),
                (Some("nobody"), _) => Login::Nobody,
                (Some("unknown"), _) => Login::Unknown,
                _ => return Err(wrong("what the login says")),
            }),
            "feedback" => {
                let kind = serde_json::from_value(arg(0).clone()).map_err(|_| wrong("problem, idea, rating or other"))?;
                let score = match arg(1) { Value::Null => None, s => Some(s.as_i64().and_then(|s| s.try_into().ok()).ok_or_else(|| wrong("a whole number as score"))?) };
                let message = if arg(2).is_null() { "" } else { text(2, "a text as message")? };
                return Ok(json!(self.feedback(kind, score, message)));
            }
            "setDetails" => self.set_details(group(0)?),
            "setInUse" => self.set_in_use(yes_or_no()?),
            "status" => return Ok(json!(self.status())),
            "flush" => self.flush(),
            "config.snapshot" => {
                let mut all = self.config().snapshot();
                // The page looks here once a minute anyway.
                all["needsToken"] = json!(self.status().needs_token);
                return Ok(all);
            }
            // A request that is on its way comes first, and takes up to 30 seconds. The other 30 are for this one.
            "config.refresh" => return Ok(json!(self.config().refresh(Duration::from_secs(61)))),
            "config.apply" => return Ok(json!(self.config().apply())),
            _ => return Err(format!("unknown method {method}")),
        }
        Ok(Value::Null)
    }
}
