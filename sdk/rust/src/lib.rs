//! Rust SDK. So far: the events waiting on a device.
mod queue;
mod world;

/// The event that says how many events were lost.
const DROPPED: &str = "events_dropped";

#[cfg(test)]
mod tests;
