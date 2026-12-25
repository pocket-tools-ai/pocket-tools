//! Writes each example as the filler model reads and writes it, in pieces:
//! the model learns the pieces it writes, never the ones it is given.
//! `cargo run --example render_training -- <functions|jq|sql> [functiongemma|qwen] < examples.jsonl > pieces.jsonl`
//!
//! Each calculation is written in that calculator's form and run by it, and
//! an example whose run doesn't give back the answer it expects is left
//! out: the model must learn to copy what the engine works out.

use std::io::{BufRead, Write};

use local_ai::{Ask, Called, Calculator, Computation, Format, arguments};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Example {
    ask: Ask,
    results: serde_json::Map<String, Value>,
    needs: Vec<String>,
    #[serde(default)]
    calc: Vec<Computation>,
    expected: Value,
}

fn leaves(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(map) => map.values().for_each(|v| leaves(v, out)),
        Value::Array(items) if items.iter().all(|i| i.is_object()) => items.iter().for_each(|v| leaves(v, out)),
        other => out.push(other.clone()),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 0.01,
        _ => match (a, b) {
            (Value::Array(x), Value::Array(y)) => {
                let mut x: Vec<String> = x.iter().map(Value::to_string).collect();
                let mut y: Vec<String> = y.iter().map(|v| v.to_string()).collect();
                x.sort();
                y.sort();
                x == y
            }
            _ => a == b,
        },
    }
}

/// Whether every value the answer expects is in what the calculation gave.
fn gives(results: &[Value], expected: &Value) -> bool {
    let mut found = Vec::new();
    for result in results {
        leaves(result, &mut found);
        let Value::Array(items) = result else { continue };
        found.push(Value::Array(items.iter().flat_map(|i| match i {
            Value::Object(map) if map.len() == 1 => map.values().cloned().collect::<Vec<_>>(),
            other => vec![other.clone()],
        }).collect()));
    }
    let Some(fields) = expected.as_object() else { return true };
    fields.values().all(|want| found.iter().any(|got| same(want, got)) || matches!(want, Value::String(_)) && found.iter().any(|got| got == want))
}

fn main() -> anyhow::Result<()> {
    let calculator = std::env::args().nth(1).and_then(|n| Calculator::named(&n)).expect("functions, jq or sql");
    let format = std::env::args().nth(2).map_or(Format::FunctionGemma, |n| Format::named(&n).expect("functiongemma or qwen"));
    let mut out = std::io::stdout().lock();
    let (mut written, mut left_out) = (0, 0);
    for line in std::io::stdin().lock().lines() {
        let example: Example = serde_json::from_str(&line?)?;
        let piece = |text: String, learn: bool| json!({ "text": text, "learn": learn });
        let mut pieces = vec![piece(example.ask.conversation(format, calculator, &[]), false)];
        let mut called: Vec<Called> = Vec::new();
        for name in &example.needs {
            pieces.push(piece(format!("{}{}", format.call(name, "{}"), format.end_call()), true));
            let call = Called { name: name.clone(), result: example.results[name].clone(), args: None };
            pieces.push(piece(format.response(&call), false));
            called.push(call);
        }
        let mut fits = true;
        // What the answer may copy: every calculation's result, and the
        // queries' (a cross question's day comes from the first query).
        let mut seen: Vec<Value> = called.iter().map(|c| c.result.clone()).collect();
        for computation in &example.calc {
            let (name, args) = computation.call(calculator, &example.ask.date);
            let result = calculator.run(&name, &args, &called, &example.ask.date);
            fits &= result.get("error").is_none();
            seen.push(result.clone());
            let call = Called { name: name.clone(), result, args: Some(args) };
            pieces.push(piece(format!("{}{}", format.call(&name, &arguments(&call)), format.end_call()), true));
            pieces.push(piece(format.response(&call), false));
        }
        fits &= gives(&seen, &example.expected);
        if !fits {
            left_out += 1;
            if left_out <= 5 {
                eprintln!("left out: {} → {}", serde_json::to_string(&example.calc.iter().map(|c| c.op.clone()).collect::<Vec<_>>())?, example.expected);
            }
            continue;
        }
        let last = match &example.expected {
            Value::Null => format!("{}{}", format.call("falten_dades", "{}"), format.end_call()),
            answer => format!("{}{}", format.call("respon", &answer.to_string()), format.end_call()),
        };
        pieces.push(piece(last, true));
        writeln!(out, "{}", json!({ "pieces": pieces }))?;
        written += 1;
    }
    eprintln!("{written} written, {left_out} left out");
    Ok(())
}
