//! Capture warnings logged while font tests run.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

use log::Level;

/// A warning or error logged during a test.
#[derive(Clone, Debug)]
pub struct Logged {
    pub level: Level,
    pub text: String,
    thread: ThreadId,
}

static RECORDS: Mutex<Vec<Logged>> = Mutex::new(Vec::new());

/// Record a message on the current thread directly so tests do not depend on
/// winning the global `log::set_logger` slot before other test harnesses run.
pub fn record(level: Level, text: String) {
    records().push(Logged {
        level,
        text,
        thread: std::thread::current().id(),
    });
}

/// Run `work` and return its value with warnings logged on this thread.
pub fn logged_during<T>(work: impl FnOnce() -> T) -> (T, Vec<Logged>) {
    let before = records().len();
    let value = work();
    let thread = std::thread::current().id();
    let logged = records()[before..]
        .iter()
        .filter(|logged| logged.thread == thread)
        .cloned()
        .collect();
    (value, logged)
}

fn records() -> MutexGuard<'static, Vec<Logged>> {
    RECORDS.lock().unwrap_or_else(PoisonError::into_inner)
}
