//! How long the store takes as a topic grows. Not run with the rest:
//! `cargo test -p tool-store --release --test scale -- --ignored --nocapture`

mod fixtures;

use std::time::{Duration, Instant};

use fixtures::{author, list_tool, log_id, op_hash, published, released};
use serde_json::json;
use tool_store::{Database, ReceivedOp, ToolStore, TopicId};

const AUTHORS: [&str; 4] = ["marta", "joan", "anna", "pau"];
const TOPIC_SIZE: usize = 5000;
const HELD: u64 = 1000;
const ON_FILE: usize = 200;

/// The `nth` operation of a topic its authors take turns writing in, each
/// on top of the one before: what a conversation looks like.
fn nth_in_turns(nth: usize) -> ReceivedOp {
    let by = |nth: usize| (AUTHORS[nth % AUTHORS.len()], (nth / AUTHORS.len()) as u64);
    let previous = nth.checked_sub(1).map(|previous| {
        let (author, seq) = by(previous);
        format!("{author}-{seq}")
    });
    let deps: Vec<&str> = previous.iter().map(String::as_str).collect();
    let (author, seq) = by(nth);
    published(author, seq, "add-item", json!({ "text": "pomes" }), &deps)
}

fn items(store: &ToolStore) -> TopicId {
    store.operations.topic("items", "").unwrap().id
}

fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = Instant::now();
    let done = work();
    (done, started.elapsed())
}

fn average(times: u32, mut work: impl FnMut()) -> Duration {
    timed(|| (0..times).for_each(|_| work())).1 / times
}

fn report(what: &str, took: Duration) {
    println!("{what:<62} {:>12.1} µs", took.as_secs_f64() * 1e6);
}

#[test]
#[ignore = "a measurement, not a check"]
fn how_long_a_growing_topic_takes() {
    let store =
        released(ToolStore::new(list_tool(""), Database::open_in_memory().unwrap()).unwrap());
    let topic = items(&store);

    let checkpoints = [1, 1000, TOPIC_SIZE];
    let mut received = 0;
    for checkpoint in checkpoints {
        // Each checkpoint is the average of the receives that end at it.
        let measured = checkpoint.min(50);
        while received < checkpoint - measured {
            store.receive(&topic, &nth_in_turns(received)).unwrap();
            received += 1;
        }
        let each = average(measured as u32, || {
            store.receive(&topic, &nth_in_turns(received)).unwrap();
            received += 1;
        });
        report(&format!("receive, the topic holding {checkpoint}"), each);

        let (draft, took) = timed(|| {
            let payload = json!({ "text": "pa" });
            store
                .operations
                .prepare(&topic, &author("marta"), "add-item", &payload, &[])
        });
        draft.unwrap();
        report(&format!("draft, the topic holding {checkpoint}"), took);
    }

    let logs = &store.operations;
    let all_logs = average(20, || {
        assert_eq!(
            logs.all_logs_for_topic(&topic).unwrap().len(),
            AUTHORS.len()
        );
    });
    report("all_logs_for_topic", all_logs);
    let marta = log_id("marta");
    let first_hundred = average(20, || {
        assert_eq!(logs.get_log(&topic, &marta, 0, 100).unwrap().len(), 100);
    });
    report("get_log, 100 operations", first_hundred);
    let whole = (TOPIC_SIZE / AUTHORS.len()) as u64;
    let whole_log = average(5, || {
        let read = logs.get_log(&topic, &marta, 0, u64::MAX).unwrap();
        assert_eq!(read.len() as u64, whole);
    });
    report(&format!("get_log, a whole log of {whole}"), whole_log);
    let by_time = average(20, || {
        let read = logs.get_log_by_timestamp(&topic, &marta, Some(100), Some(200));
        assert_eq!(read.unwrap().len(), 100);
    });
    report("get_log_by_timestamp, 100 operations", by_time);

    let (last_author, last_seq) = (
        AUTHORS[(TOPIC_SIZE - 1) % AUTHORS.len()],
        (TOPIC_SIZE - 1) / AUTHORS.len(),
    );
    let newest = format!("{last_author}-{last_seq}");
    let removes_the_first = published(
        "remover",
        0,
        "remove-item",
        json!({ "item": op_hash("marta-0") }),
        &[&newest],
    );
    let ((), took) = timed(|| store.receive(&topic, &removes_the_first).unwrap());
    assert_eq!(
        logs.all_logs_for_topic(&topic).unwrap().len(),
        AUTHORS.len() + 1
    );
    report(
        "receive, its rule reading the topic's first operation",
        took,
    );
}

#[test]
#[ignore = "a measurement, not a check"]
fn how_long_held_operations_take() {
    let store =
        released(ToolStore::new(list_tool(""), Database::open_in_memory().unwrap()).unwrap());
    let topic = items(&store);
    let nth = |seq: u64| published("marta", seq, "add-item", json!({ "text": "pa" }), &[]);

    let ((), held) = timed(|| {
        for seq in (1..HELD).rev() {
            store.receive(&topic, &nth(seq)).unwrap();
        }
    });
    report(
        &format!("receive newest first, {} held, each", HELD - 1),
        held / (HELD as u32 - 1),
    );
    let ((), woke) = timed(|| store.receive(&topic, &nth(0)).unwrap());
    let logs = store.operations.all_logs_for_topic(&topic).unwrap();
    assert_eq!(logs[0].length, HELD);
    report(
        &format!("receive the one that wakes all {}", HELD - 1),
        woke,
    );
}

#[test]
#[ignore = "a measurement, not a check"]
fn how_long_a_topic_on_a_file_takes() {
    let dir = tempfile::tempdir().unwrap();
    let database = Database::open(&dir.path().join("tool.db")).unwrap();
    let store = released(ToolStore::new(list_tool(""), database).unwrap());
    let topic = items(&store);

    let mut received = 0;
    let each = average(ON_FILE as u32, || {
        store.receive(&topic, &nth_in_turns(received)).unwrap();
        received += 1;
    });
    report(
        &format!("receive on a file, the first {ON_FILE}, each"),
        each,
    );
}
