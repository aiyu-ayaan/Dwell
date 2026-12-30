# Connecting an app, step by step

Do these in order. Stop and ask the person where it says so.

1. `list_apps`. If the app is there, use its `id`. If not, ask for its name, where it runs and the team's time zone, then `create_app`. The time zone cannot be changed later, so never guess it. Give `dev_app: true`, so the app also gets a development app. If the live app exists without one, make it with `create_app`, the name with " (dev)" and `dev: true`.
2. `get_connect_file`. Save the answer as `dwell-services.json`: `app/src/main/assets/` on Android, beside the entry file on the web, beside `Cargo.toml` for Rust. Everything in it is public. Do this twice: local and debug builds get the file of the development app, release builds the file of the live app. On Android put the development file into `app/src/debug/assets/` and the live one into `app/src/release/assets/`. On the web and in Rust let the build choose the file.
3. Read the guide topic of each platform (`web`, `android`, `rust`, or `api` for others) and add the library. The app must start and work when Dwell cannot be reached.
4. Consent. Nothing is recorded before `setConsent(true)`. Call it only after the person using the app agreed. Ask the developer where the app asks for this. Never switch it on by default without their word.
5. Sign-in. If the app has accounts, `get_app_login` says how it can say who signed in. The settings for it are only in the admin app.
6. Events. Look at `list_events` first, agree the list with the developer, then `add_events` and `describe_event` for each. Never send names, email addresses or passwords in custom fields.
7. Controls, if the app needs values that change without an update: topic `controls`.
8. Run the local or debug build, which sends to the development app, agree to consent, do something, then `check_connection`. If a platform is missing: is the file in the right place, was consent given, can the device reach the address in the file?
9. Android, optional: `./gradlew signingReport`, then `allow_android_build`. `require_listed_android_builds` blocks everything else. Switch it on only when the person asks, after an app release with the library that proves itself, and after it worked on a real phone.

Feedback form, if wanted: a ready dialog, or the app's own design. See "Feedback" in the platform's guide.
