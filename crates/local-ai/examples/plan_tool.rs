//! The plan format's data, from stdin to stdout, one JSON object per line:
//! `plan_tool gold` runs each example's gold plan and keeps the examples
//! where it gives an answer (or none, for a question without one), with
//! that answer as `expected`; `plan_tool render <qwen|lfm|functiongemma>`
//! writes them as the model reads and writes them.

use std::io::{BufRead, Write};

use local_ai::{Filled, Format, Plan, PlanAsk};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Example {
    ask: PlanAsk,
    gold: Plan,
    /// The gold plan in the words of `local_ai::words`.
    #[serde(default)]
    paraules: Option<String>,
    #[serde(default)]
    expected: Value,
}

/// The lines of a plan in words, with the answer's fields in the order the
/// schema has them, which is the order the grammar holds the model to.
fn ordered(words: &str, schema: &Value) -> Option<String> {
    let mut lines = words.lines();
    let first = lines.next()?;
    let lines: Vec<&str> = lines.collect();
    let mut out = vec![first.to_string()];
    for key in schema.get("properties")?.as_object()?.keys() {
        out.push(lines.iter().find(|line| line.starts_with(&format!("{key}: ")))?.to_string());
    }
    (out.len() == lines.len() + 1).then(|| out.join("\n"))
}

fn main() -> anyhow::Result<()> {
    let mode = std::env::args().nth(1).expect("gold or render");
    let format = std::env::args().nth(2).and_then(|n| Format::named(&n));
    let mut out = std::io::stdout().lock();
    let (mut kept, mut dropped) = (0, 0);
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let example: Example = serde_json::from_str(&line)?;
        if mode == "words" {
            // Keeps the examples whose plan in words gives the expected answer.
            let records_of = |name: &str| example.ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone()));
            let words = match (&example.paraules, &example.gold.filtre) {
                (_, None) => Some(local_ai::words::DECLINED.to_string()),
                (Some(words), _) => ordered(words, &example.ask.schema),
                _ => None,
            };
            let same = words.as_deref().and_then(|words| local_ai::words::compile(words).ok()).is_some_and(|plan| {
                match (plan.answer(&example.ask.schema, records_of), &example.expected) {
                    (Filled::Answer(answer), expected) => &answer == expected,
                    (Filled::NotEnoughData, expected) => expected.is_null(),
                }
            });
            if !same {
                dropped += 1;
                if std::env::var_os("VERBOSE").is_some() {
                    eprintln!("✗ {}\n    {:?}", example.gold.filtre.as_deref().unwrap_or("null"), words);
                }
                continue;
            }
            let mut whole: Value = serde_json::from_str(&line)?;
            whole["paraules"] = json!(words);
            writeln!(out, "{whole}")?;
            kept += 1;
            continue;
        }
        if mode == "render" {
            let format = format.expect("a format");
            let written = match (std::env::args().nth(3).as_deref(), &example.paraules) {
                (Some("words"), Some(words)) => format!("{words}{}", local_ai::turn_end(format)),
                (Some("words"), None) => continue,
                _ => example.gold.written(format),
            };
            let words = std::env::args().nth(3).as_deref() == Some("words");
            let pieces = json!([{ "text": example.ask.prompt_in(format, words), "learn": false }, { "text": written, "learn": true }]);
            writeln!(out, "{}", json!({ "pieces": pieces }))?;
            kept += 1;
            continue;
        }
        let names_offered = example.gold.consultes.iter().all(|n| example.ask.queries.iter().any(|q| &q.name == n));
        let filled = example.gold.answer(&example.ask.schema, |name| {
            example.ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone()))
        });
        let expected = match (&filled, &example.gold.filtre) {
            (Filled::Answer(answer), Some(_)) if names_offered => answer.clone(),
            (Filled::NotEnoughData, None) => Value::Null,
            _ => {
                dropped += 1;
                continue;
            }
        };
        let mut whole: Value = serde_json::from_str(&line)?;
        whole["expected"] = expected;
        writeln!(out, "{whole}")?;
        kept += 1;
    }
    eprintln!("{kept} kept, {dropped} dropped");
    Ok(())
}
