//! Capture warnings logged while font tests run.

use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread::ThreadId;

use log::{Level, LevelFilter, Log, Metadata, Record};

/// A warning or error logged during a test.
#[derive(Clone, Debug)]
pub struct Logged {
    pub level: Level,
    pub text: String,
    thread: ThreadId,
}

static RECORDS: Mutex<Vec<Logged>> = Mutex::new(Vec::new());
static KEEPER: Keeper = Keeper;

struct Keeper;

impl Log for Keeper {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            records().push(Logged {
                level: record.level(),
                text: record.args().to_string(),
                thread: std::thread::current().id(),
            });
        }
    }

    fn flush(&self) {}
}

/// Keep warnings and errors logged from now on.
pub fn start() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        if log::set_logger(&KEEPER).is_ok() {
            log::set_max_level(LevelFilter::Warn);
        }
    });
}

/// Run `work` and return its value with warnings logged on this thread.
pub fn logged_during<T>(work: impl FnOnce() -> T) -> (T, Vec<Logged>) {
    start();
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
