//! What a person would see for each question of a set: the answer, how it
//! was read, the records it came from and the other readings a tap away.
//!
//! ask_show <cases.jsonl> <planner.gguf>   (env: EMBEDDER, THREADS, LIMIT)

use anyhow::Result;
use local_ai::{Embedder, Filled, Filler, PlanAsk, Planning, Side, nearest, words};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Case {
    ask: PlanAsk,
    expected: Value,
}

fn routed(ask: &PlanAsk, embedder: &Embedder) -> Result<PlanAsk> {
    let mut ask = ask.clone();
    let question = &embedder.embed(Side::Query, &[&ask.instruction])?[0];
    let tools = local_ai::tools_of(&ask.queries);
    let texts: Vec<String> = tools
        .iter()
        .map(|t| format!("{t}: {}", ask.queries.iter().filter(|q| &q.tool == t).map(|q| q.description.clone()).collect::<Vec<_>>().join(" ")))
        .collect();
    let vectors = embedder.embed(Side::Passage, &texts.iter().map(String::as_str).collect::<Vec<_>>())?;
    let kept: Vec<String> = nearest(question, &vectors, 4).into_iter().map(|i| tools[i].clone()).collect();
    ask.queries.retain(|q| kept.contains(&q.tool));
    Ok(ask)
}

fn brief(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() > 110 { format!("{}…", text.chars().take(110).collect::<String>()) } else { text }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cases = std::fs::read_to_string(args.next().expect("a cases file"))?;
    let model = args.next().expect("a planner model");
    let env = |name: &str| std::env::var(name).ok();
    let threads: i32 = env("THREADS").and_then(|t| t.parse().ok()).unwrap_or(8);
    let limit: usize = env("LIMIT").and_then(|t| t.parse().ok()).unwrap_or(usize::MAX);
    let embedder = Embedder::load(std::path::Path::new(&env("EMBEDDER").expect("EMBEDDER")), threads)?;
    let filler = Filler::load(std::path::Path::new(&model), threads)?;
    let how = Planning { sure_to_decline: 0.9, trace: true, words: true, ..Planning::default() };
    for line in cases.lines().filter(|l| !l.trim().is_empty()).take(limit) {
        let case: Case = serde_json::from_str(line)?;
        let ask = routed(&case.ask, &embedder)?;
        println!("\n❓ {}", case.ask.instruction);
        let (plan, filled, timings) = match filler.plan(&ask, how) {
            Ok(planned) => planned,
            Err(error) => {
                println!("   No ho he sabut respondre. ({error:#})");
                continue;
            }
        };
        let trust = words::Trust::of(timings.held());
        let records_of = |name: &str| ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone()));
        match (&filled, trust) {
            (Filled::NotEnoughData, _) if plan.filtre.is_none() => println!("   Cap eina té aquesta informació."),
            (Filled::NotEnoughData, _) => println!("   No he trobat res que hi encaixi."),
            (Filled::Answer(_), words::Trust::Unsure) => println!("   No n'estic prou segur per respondre. Prova de dir-ho d'una altra manera."),
            (Filled::Answer(_), _) => {
                let written = timings.calls.last().cloned().unwrap_or_default();
                for field in words::shown(&written, &ask, records_of)? {
                    println!("   {}: {}{}", field.key, brief(&field.value), if trust == words::Trust::Check { "   ⚠ comprova-ho" } else { "" });
                    println!("      {} ({} registres)", field.how, field.records.len());
                    for record in field.records.iter().take(if trust == words::Trust::Check { 3 } else { 0 }) {
                        println!("        · {}", brief(record));
                    }
                    for other in &field.otherwise {
                        println!("      ↻ {} → {}", other.how, brief(&other.value));
                    }
                }
            }
        }
        println!("   [confiança {:.2}; esperat {}]", timings.held(), brief(&case.expected));
    }
    Ok(())
}
