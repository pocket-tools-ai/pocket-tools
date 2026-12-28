//! What `CrashesOutsideRust.kt` keeps of a crash no panic hook saw. Only
//! Android has any.

use std::{fs, io, path::Path};

use prost::Message;
use serde::Serialize;

const EXCEPTION: &str = "exception.txt";
const TOMBSTONE: &str = "tombstone.pb";

/// The fields an error report takes.
#[derive(Debug, PartialEq, Serialize, specta::Type)]
pub struct CrashOutsideRust {
    name: String,
    message: String,
    stack: String,
}

pub fn read(kept_in: &Path) -> io::Result<Option<CrashOutsideRust>> {
    if let Some(stack) = read_if_kept(&kept_in.join(EXCEPTION))? {
        return Ok(Some(of_exception(&String::from_utf8_lossy(&stack))));
    }
    let tombstone = read_if_kept(&kept_in.join(TOMBSTONE))?;
    Ok(tombstone.map(|bytes| of_tombstone(&bytes)))
}

pub fn forget(kept_in: &Path) -> io::Result<()> {
    for file in [EXCEPTION, TOMBSTONE] {
        match fs::remove_file(kept_in.join(file)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn read_if_kept(file: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

fn of_exception(stack: &str) -> CrashOutsideRust {
    let thrown = stack.lines().next().unwrap_or_default();
    let (name, message) = thrown.split_once(": ").unwrap_or((thrown, ""));
    CrashOutsideRust {
        name: name.to_string(),
        message: message.to_string(),
        stack: stack.to_string(),
    }
}

fn of_tombstone(bytes: &[u8]) -> CrashOutsideRust {
    let tombstone = Tombstone::decode(bytes).unwrap_or_else(|error| {
        log::warn!("Android's record of a crash could not be read: {error}");
        Tombstone::default()
    });
    let crashed = tombstone.threads.get(&tombstone.tid);
    let frames = crashed.map_or(&[][..], |thread| &thread.current_backtrace);
    let signal = tombstone.signal_info.unwrap_or_default();
    let cause = tombstone.causes.into_iter().next();
    let why = [
        cause.map(|cause| cause.human_readable).unwrap_or_default(),
        tombstone.abort_message,
        signal.code_name,
        "Android kept no details".to_string(),
    ];
    let why = why.into_iter().find(|why| !why.is_empty());
    let place = frames.first().map(|frame| &frame.function_name);
    let place = place.filter(|function| !function.is_empty());
    CrashOutsideRust {
        name: if signal.name.is_empty() {
            "NativeCrash".to_string()
        } else {
            signal.name
        },
        message: why
            .map(|why| without_process_numbers(&why))
            .into_iter()
            .chain(place.map(|f| format!("in {f}")))
            .collect::<Vec<_>>()
            .join(" "),
        stack: frames
            .iter()
            .enumerate()
            .map(|(depth, frame)| {
                format!(
                    "#{depth:02} pc {:016x} {} ({}+{}) (BuildId: {})\n",
                    frame.rel_pc,
                    frame.file_name,
                    frame.function_name,
                    frame.function_offset,
                    frame.build_id
                )
            })
            .collect(),
    }
}

/// Sentry groups by the message: with them, every crash would be another issue.
fn without_process_numbers(message: &str) -> String {
    let of_a_kind = message
        .as_bytes()
        .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit());
    let parts = of_a_kind.map(|part| {
        let is_long_number = part.len() > 3 && part[0].is_ascii_digit();
        if is_long_number {
            "…".into()
        } else {
            String::from_utf8_lossy(part)
        }
    });
    parts.collect()
}

// The few fields read here of Android's `system/core/debuggerd/proto/tombstone.proto`.

#[derive(Clone, PartialEq, Message)]
struct Tombstone {
    #[prost(uint32, tag = "6")]
    tid: u32,
    #[prost(message, optional, tag = "10")]
    signal_info: Option<Signal>,
    #[prost(string, tag = "14")]
    abort_message: String,
    #[prost(message, repeated, tag = "15")]
    causes: Vec<Cause>,
    #[prost(btree_map = "uint32, message", tag = "16")]
    threads: std::collections::BTreeMap<u32, Thread>,
}

#[derive(Clone, PartialEq, Message)]
struct Signal {
    #[prost(string, tag = "2")]
    name: String,
    #[prost(string, tag = "4")]
    code_name: String,
}

#[derive(Clone, PartialEq, Message)]
struct Cause {
    #[prost(string, tag = "1")]
    human_readable: String,
}

#[derive(Clone, PartialEq, Message)]
struct Thread {
    #[prost(message, repeated, tag = "4")]
    current_backtrace: Vec<BacktraceFrame>,
}

#[derive(Clone, PartialEq, Message)]
struct BacktraceFrame {
    #[prost(uint64, tag = "1")]
    rel_pc: u64,
    #[prost(string, tag = "4")]
    function_name: String,
    #[prost(uint64, tag = "5")]
    function_offset: u64,
    #[prost(string, tag = "6")]
    file_name: String,
    #[prost(string, tag = "8")]
    build_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_crash_is_told_with_where_it_was_until_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()).unwrap(), None);
        let frame = BacktraceFrame {
            rel_pc: 0x21fc810,
            function_name: "tokio::task::spawn".to_string(),
            function_offset: 32,
            file_name: "libtauri_app_lib.so".to_string(),
            build_id: "ab12".to_string(),
        };
        let crashed = Thread {
            current_backtrace: vec![frame],
        };
        let tombstone = Tombstone {
            tid: 7,
            signal_info: Some(Signal {
                name: "SIGSEGV".to_string(),
                code_name: "SEGV_ACCERR".to_string(),
            }),
            abort_message: String::new(),
            causes: vec![Cause {
                human_readable: "stack overflow".to_string(),
            }],
            threads: [(3, Thread::default()), (7, crashed)].into(),
        };
        fs::write(dir.path().join(TOMBSTONE), tombstone.encode_to_vec()).unwrap();

        let crash = read(dir.path()).unwrap().unwrap();
        assert_eq!(crash.name, "SIGSEGV");
        assert_eq!(crash.message, "stack overflow in tokio::task::spawn");
        assert_eq!(
            crash.stack,
            "#00 pc 00000000021fc810 libtauri_app_lib.so (tokio::task::spawn+32) (BuildId: ab12)\n"
        );

        forget(dir.path()).unwrap();
        assert_eq!(read(dir.path()).unwrap(), None);
    }

    #[test]
    fn the_same_crash_reads_the_same_whatever_its_process_was() {
        assert_eq!(
            without_process_numbers(
                "[linux.cc:763] Render process (28433)'s crash wasn't handled…"
            ),
            "[linux.cc:763] Render process (…)'s crash wasn't handled…"
        );
    }

    #[test]
    fn a_crash_android_kept_nothing_of_is_told_too() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(TOMBSTONE), []).unwrap();
        let crash = read(dir.path()).unwrap().unwrap();
        assert_eq!(crash.name, "NativeCrash");
        assert_eq!(crash.message, "Android kept no details");
    }

    #[test]
    fn an_exception_is_told_by_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let stack = "java.lang.IllegalStateException: no view\n\tat a.b.C.d(C.kt:3)\n";
        fs::write(dir.path().join(EXCEPTION), stack).unwrap();
        let crash = read(dir.path()).unwrap().unwrap();
        assert_eq!(crash.name, "java.lang.IllegalStateException");
        assert_eq!(crash.message, "no view");
        assert_eq!(crash.stack, stack);
    }
}
