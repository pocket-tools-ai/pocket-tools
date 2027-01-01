//! The operations of a topic in an order that is the same on every device, each
//! after those its payload names. A clock that is behind dates an operation
//! before the one it is about, so the time alone would not do.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::OwnData;
use crate::api::TopicLog;

#[derive(Debug)]
struct Operation {
    hash: String,
    timestamp: i128,
    /// Of those in its payload, the ones that are here.
    names: Vec<String>,
    json: Value,
}

struct Log {
    /// Oldest first, and only those with no place yet.
    left: std::iter::Peekable<std::vec::IntoIter<Operation>>,
    last_time: i128,
}

pub(super) fn read(args: &[Value], own_data: &OwnData) -> Result<Value, String> {
    let [topic] = args else {
        return Err("operationsInOrder takes the id of a topic".to_string());
    };
    let logs = own_data("allLogsForTopic", vec![topic.clone()])?;
    let logs: Vec<TopicLog> = serde_json::from_value(logs).map_err(|error| error.to_string())?;
    let mut operations = Vec::new();
    for log in logs {
        let whole = vec![
            topic.clone(),
            json!(log.log_id),
            json!(0),
            json!(log.length),
        ];
        match own_data("getLog", whole)? {
            Value::Array(of_log) => operations.push(of_log),
            _ => return Err("a log is a list".to_string()),
        }
    }
    Ok(Value::Array(in_order(operations)))
}

fn in_order(logs: Vec<Vec<Value>>) -> Vec<Value> {
    let hash_of = |json: &Value| json["hash"].as_str().unwrap_or_default().to_string();
    let known: HashSet<String> = logs.iter().flatten().map(hash_of).collect();
    let mut logs: Vec<Log> = logs
        .into_iter()
        .map(|log| {
            let operations = log.into_iter().map(|json| {
                let mut names = Vec::new();
                add_named(&json["payload"], &known, &mut names);
                Operation {
                    hash: hash_of(&json),
                    timestamp: json["timestamp"].as_i64().unwrap_or_default().into(),
                    names,
                    json,
                }
            });
            let operations: Vec<Operation> = operations.collect();
            Log {
                left: operations.into_iter().peekable(),
                last_time: i128::MIN,
            }
        })
        .collect();
    let mut time_of: HashMap<String, i128> = HashMap::new();
    let mut placed = Vec::new();
    loop {
        let placed_before = placed.len();
        for log in &mut logs {
            // Each log keeps its own order, so the next waits for those it names,
            // and the rest of its log for it.
            let names_only_placed = |next: &Operation, time_of: &HashMap<String, i128>| -> bool {
                next.names.iter().all(|name| time_of.contains_key(name))
            };
            while let Some(operation) = log.left.next_if(|next| names_only_placed(next, &time_of)) {
                let after_named = operation.names.iter().map(|name| time_of[name] + 1);
                let time = after_named
                    .chain([operation.timestamp, log.last_time.saturating_add(1)])
                    .max()
                    .expect("there are two at least");
                log.last_time = time;
                time_of.insert(operation.hash.clone(), time);
                placed.push((time, operation.hash, operation.json));
            }
        }
        if placed.len() == placed_before {
            break;
        }
    }
    placed.sort_by(|(time, hash, _), (other_time, other_hash, _)| {
        (time, hash).cmp(&(other_time, other_hash))
    });
    placed.into_iter().map(|(_, _, json)| json).collect()
}

fn add_named(payload: &Value, known: &HashSet<String>, names: &mut Vec<String>) {
    match payload {
        Value::String(text) if known.contains(text) => names.push(text.clone()),
        Value::Array(items) => {
            for item in items {
                add_named(item, known, names);
            }
        }
        Value::Object(fields) => {
            for field in fields.values() {
                add_named(field, known, names);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(hash: &str, timestamp: u64, payload: Value) -> Value {
        json!({ "hash": hash, "timestamp": timestamp, "payload": payload })
    }

    fn hashes(logs: Vec<Vec<Value>>) -> Vec<String> {
        let ops = in_order(logs);
        let hashes = ops
            .iter()
            .map(|op| op["hash"].as_str().unwrap().to_string());
        hashes.collect()
    }

    #[test]
    fn they_are_by_time_whatever_the_order_of_the_logs() {
        let marta = vec![op("a", 1, json!({})), op("c", 3, json!({}))];
        let joan = vec![op("b", 2, json!({})), op("d", 3, json!({}))];
        let expected = ["a", "b", "c", "d"];
        assert_eq!(hashes(vec![marta.clone(), joan.clone()]), expected);
        assert_eq!(hashes(vec![joan, marta]), expected);
    }

    #[test]
    fn each_comes_after_what_it_names_and_after_what_its_author_wrote_before() {
        let marta = vec![op("item", 50, json!({ "text": "pa" }))];
        // His clock is behind.
        let joan = vec![
            op("tick", 2, json!({ "of": [{ "item": "item" }] })),
            op("after", 3, json!({})),
        ];
        assert_eq!(hashes(vec![joan, marta]), ["item", "tick", "after"]);
    }

    #[test]
    fn what_is_not_here_is_not_waited_for() {
        let joan = vec![op("tick", 2, json!({ "item": "elsewhere" }))];
        assert_eq!(hashes(vec![joan]), ["tick"]);
    }
}
