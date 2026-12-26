//! The `log` crate takes one logger, once, and a push handled before the app starts already
//! needs one: it logs to the system's log, and the app then swaps what the logger writes to.

use std::sync::{OnceLock, RwLock};

use log::{LevelFilter, Log, Metadata, Record};

struct SwappableLogger(RwLock<Box<dyn Log>>);

static LOGGER: OnceLock<&'static SwappableLogger> = OnceLock::new();

impl SwappableLogger {
    fn writing_to(&self) -> std::sync::RwLockReadGuard<'_, Box<dyn Log>> {
        self.0
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Log for SwappableLogger {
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

fn install(log: Box<dyn Log>) -> &'static SwappableLogger {
    let logger: &'static SwappableLogger = Box::leak(Box::new(SwappableLogger(RwLock::new(log))));
    // Nothing else in the process sets one.
    let _ = log::set_logger(logger);
    logger
}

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
