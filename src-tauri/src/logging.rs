//! The process's one logger: the `log` crate takes one, once. A push handled
//! before the app starts logs to the system's log; once the app starts, the
//! log plugin's targets take over, the terminal and the app's log folder.
//! Whoever comes first sets this one, and the app swaps what it writes to.

use std::sync::{OnceLock, RwLock};

use log::{LevelFilter, Log, Metadata, Record};

struct Swappable(RwLock<Box<dyn Log>>);

static LOGGER: OnceLock<&'static Swappable> = OnceLock::new();

impl Swappable {
    fn writing_to(&self) -> std::sync::RwLockReadGuard<'_, Box<dyn Log>> {
        self.0
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Log for Swappable {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.writing_to().enabled(metadata)
    }

    fn log(&self, record: &Record) {
        self.writing_to().log(record);
    }

    fn flush(&self) {
        self.writing_to().flush();
    }
}

fn install(log: Box<dyn Log>) -> &'static Swappable {
    let logger: &'static Swappable = Box::leak(Box::new(Swappable(RwLock::new(log))));
    // Nothing else in the process sets one.
    let _ = log::set_logger(logger);
    logger
}

/// Whatever the process logged to until now, it logs to `log` from now on.
pub fn log_to(level: LevelFilter, log: Box<dyn Log>) {
    let mut log = Some(log);
    let logger = LOGGER.get_or_init(|| install(log.take().expect("taken once")));
    if let Some(log) = log {
        *logger
            .0
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = log;
    }
    log::set_max_level(level);
}

/// What a push handled with no app logs to: Android's system log, which
/// `adb logcat` shows. Once the app starts, it logs where the app does.
#[cfg(target_os = "android")]
pub fn log_to_the_system_unless_the_app_does() {
    LOGGER.get_or_init(|| {
        let config = android_logger::Config::default()
            .with_max_level(LevelFilter::Info)
            .with_tag("einesdebutxaca");
        log::set_max_level(LevelFilter::Info);
        install(Box::new(android_logger::AndroidLogger::new(config)))
    });
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<String>>>);

    impl Log for Kept {
        fn enabled(&self, _: &Metadata) -> bool {
            true
        }
        fn log(&self, record: &Record) {
            self.0.lock().unwrap().push(record.args().to_string());
        }
        fn flush(&self) {}
    }

    // The only test that logs: the logger is the whole process's.
    #[test]
    fn what_comes_after_the_app_starts_goes_where_the_app_logs() {
        let (before, after) = (Kept::default(), Kept::default());
        log_to(LevelFilter::Info, Box::new(before.clone()));
        log::info!("a push, with no app");
        log_to(LevelFilter::Info, Box::new(after.clone()));
        log::info!("the app");
        assert_eq!(*before.0.lock().unwrap(), ["a push, with no app"]);
        assert_eq!(*after.0.lock().unwrap(), ["the app"]);
    }
}
