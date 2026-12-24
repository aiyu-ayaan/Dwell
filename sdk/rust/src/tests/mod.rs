mod api;
mod cases;
mod controls;
mod events;
mod outage;
mod fake;
mod login;
mod people;
mod queue;
mod server;
mod world;

/// A new empty folder for one test.
fn folder(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("dwell-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&path).unwrap();
    path
}
