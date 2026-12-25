//! How many questions the plan format gets right.
//! `plan_eval <examples.jsonl> <model.gguf>...`, each line
//! `{ ask, expected, needs? }`. `ROUTE=1 EMBEDDER=<e5.gguf>` offers only the
//! queries of the four tools closest to the question, as the engine would;
//! `GOLD=1` scores each example's gold plan instead of a model's.

use std::{collections::BTreeMap, path::PathBuf, time::Instant};

use anyhow::Result;
use local_ai::{Embedder, Filled, Filler, Format, Plan, PlanAsk, Planning, Side, nearest};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Case {
    ask: PlanAsk,
    expected: Value,
    #[serde(default)]
    gold: Option<Plan>,
    #[serde(default)]
    needs: Vec<String>,
    #[serde(default)]
    kind: String,
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_lowercase(),
        other => other.to_string(),
    }
}

fn same(expected: &Value, got: Option<&Value>) -> bool {
    let Some(got) = got else { return false };
    match (expected, got) {
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 0.01,
        (Value::String(_), Value::String(_)) => {
            let (a, b) = (text(expected), text(got));
            !b.is_empty() && (a == b || a.contains(&b) || b.contains(&a))
        }
        (Value::Array(a), Value::Array(b)) => {
            let mut a: Vec<String> = a.iter().map(text).collect();
            let mut b: Vec<String> = b.iter().map(text).collect();
            a.sort();
            b.sort();
            b.dedup();
            a == b
        }
        (a, b) => a == b,
    }
}

fn right(expected: &Value, filled: &Filled) -> bool {
    match (expected, filled) {
        (Value::Null, Filled::NotEnoughData) => true,
        (Value::Object(fields), Filled::Answer(answer)) => fields.iter().all(|(key, value)| same(value, answer.get(key.as_str()))),
        _ => false,
    }
}

/// The ask with only the queries of the tools closest to the question.
fn route(ask: &PlanAsk, embedder: &Embedder, env: &dyn Fn(&str) -> Option<String>) -> Result<PlanAsk> {
    let mut ask = ask.clone();
    let question = &embedder.embed(Side::Query, &[&ask.instruction])?[0];
    let tools = local_ai::tools_of(&ask.queries);
    // A tool is found by what its queries say they hold and, with
    // ROUTE_VALUES, by the texts their records hold.
    let said_of = |q: &local_ai::Offered| match env("ROUTE_VALUES") {
        Some(_) => format!("{} {}", q.description, local_ai::values_of(q)),
        None => q.description.clone(),
    };
    let texts: Vec<String> = tools
        .iter()
        .map(|t| {
            let said: Vec<String> = ask.queries.iter().filter(|q| &q.tool == t).map(said_of).collect();
            format!("{t}: {}", said.join(" "))
        })
        .collect();
    let vectors = embedder.embed(Side::Passage, &texts.iter().map(String::as_str).collect::<Vec<_>>())?;
    let keep: usize = env("ROUTE_TOOLS").and_then(|k| k.parse().ok()).unwrap_or(4);
    let kept: Vec<String> = nearest(question, &vectors, keep).into_iter().map(|i| tools[i].clone()).collect();
    ask.queries.retain(|q| kept.contains(&q.tool));
    Ok(ask)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cases: Vec<Case> = std::fs::read_to_string(args.next().expect("an examples file"))?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| Ok(serde_json::from_str(l)?))
        .collect::<Result<_>>()?;
    let env = |name: &str| std::env::var(name).ok();
    let threads: i32 = env("THREADS").and_then(|t| t.parse().ok()).unwrap_or(8);
    let limit: usize = env("LIMIT").and_then(|t| t.parse().ok()).unwrap_or(usize::MAX);
    let verbose = env("VERBOSE").is_some();
    let gold = env("GOLD").is_some();
    let how = Planning {
        sure_to_decline: env("SURE_TO_DECLINE").and_then(|t| t.parse().ok()).unwrap_or(0.0),
        votes: env("VOTES").and_then(|t| t.parse().ok()).unwrap_or(1),
        temperature: env("TEMPERATURE").and_then(|t| t.parse().ok()).unwrap_or(0.7),
        repairs: env("REPAIRS").and_then(|t| t.parse().ok()).unwrap_or(3),
        trace: env("TRACE").is_some(),
        words: env("WORDS").is_some(),
    };
    let cases: Vec<&Case> = cases.iter().take(limit).collect();
    for path in args.map(PathBuf::from) {
        let loading = Instant::now();
        let mut embedder = match env("EMBEDDER") {
            Some(path) => Some(Embedder::load(std::path::Path::new(&path), threads)?),
            None => None,
        };
        // As an engine short of memory would: the router's model is let go
        // before the planner writes, so every question is routed first.
        let mut routed: Vec<PlanAsk> = Vec::new();
        if env("ROUTE_FIRST").is_some() {
            for case in &cases {
                routed.push(route(&case.ask, embedder.as_ref().expect("EMBEDDER"), &env)?);
            }
            embedder = None;
        }
        let mut filler = Filler::load(&path, threads)?;
        if let Some(format) = env("FORMAT").and_then(|f| Format::named(&f)) {
            filler.format = format;
        }
        let loaded = loading.elapsed();
        let (mut whole, mut chose, mut offered, mut failed, mut invalid, mut tapped) = (0, 0, 0, 0, 0, 0);
        let mut by_kind: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let (mut times, mut reading, mut writing, mut prompt_tokens) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut ahead = Vec::new();
        let mut offered_count: Vec<usize> = Vec::new();
        for (index, case) in cases.iter().enumerate() {
            let started = Instant::now();
            let ask = match (routed.get(index), &embedder, env("ROUTE").is_some()) {
                (Some(ask), _, _) => ask.clone(),
                (None, Some(embedder), true) => route(&case.ask, embedder, &env)?,
                _ => case.ask.clone(),
            };
            offered_count.push(ask.queries.len());
            offered += usize::from(case.needs.iter().all(|n| ask.queries.iter().any(|q| &q.name == n)));
            if env("ROUTE_ONLY").is_some() {
                continue;
            }
            let records_of = |name: &str| ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone()));
            let planned = match (&case.gold, gold) {
                (Some(plan), true) => Ok((plan.clone(), plan.answer(&case.ask.schema, records_of), Default::default())),
                _ => filler.plan(&ask, how),
            };
            let (plan, filled, timings) = match planned {
                Ok(planned) => planned,
                Err(error) => {
                    failed += 1;
                    if verbose {
                        println!("  ✗ {}: {error:#}", case.ask.instruction);
                    }
                    times.push(started.elapsed());
                    continue;
                }
            };
            let mut ran_badly = false;
            if plan.filtre.is_some() && filled == Filled::NotEnoughData && !case.expected.is_null() {
                ran_badly = true;
                invalid += 1;
            }
            times.push(started.elapsed());
            reading.push(timings.reading);
            ahead.push(timings.fixed);
            writing.push(timings.writing);
            prompt_tokens.push(timings.prompt_tokens);
            chose += usize::from(case.needs.iter().all(|n| plan.consultes.contains(n)) && (!case.needs.is_empty() || plan.filtre.is_none()));
            let ok = right(&case.expected, &filled);
            whole += usize::from(ok);
            // What a person could still get with one tap on another reading
            // of a number: a count for a sum, another field.
            let written = timings.calls.last().cloned().unwrap_or_default();
            let lines: Vec<&str> = written.trim().lines().collect();
            let one_tap = how.words && !ok && lines.iter().enumerate().skip(1).any(|(at, line)| {
                let Some((key, phrase)) = line.split_once(": ") else { return false };
                local_ai::words::alternatives(phrase, &ask).iter().any(|other| {
                    let mut changed: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
                    changed[at] = format!("{key}: {other}");
                    local_ai::words::compile(&changed.join("\n")).is_ok_and(|plan| right(&case.expected, &plan.answer(&case.ask.schema, records_of)))
                })
            });
            tapped += usize::from(one_tap);
            let kind = by_kind.entry(case.kind.as_str()).or_default();
            kind.0 += usize::from(ok);
            kind.1 += 1;
            if how.trace {
                let doubts: Vec<Value> = timings.steps.iter().enumerate().filter(|(_, s)| s.held < 0.95).map(|(i, s)| serde_json::json!([i, s.piece, s.held, s.other, s.other_held])).collect();
                let least = timings.steps.iter().map(|s| s.held).fold(1.0f32, f32::min);
                let whole_plan: f32 = timings.steps.iter().map(|s| s.held.max(1e-6).ln()).sum::<f32>().exp();
                println!(
                    "TRACE {}",
                    serde_json::json!({"q": case.ask.instruction, "ok": ok, "kind": case.kind, "pla": plan.filtre, "consultes": plan.consultes, "least": least, "whole": whole_plan, "agreed": [timings.agreed.0, timings.agreed.1], "doubts": doubts, "expected": case.expected})
                );
            }
            if verbose && plan.filtre.is_none() {
                println!("  · no hi ha dades (seguretat {:.3}), i {}: {}", timings.sure, if case.expected.is_null() { "és cert" } else { "no és cert" }, case.ask.instruction);
            }
            if verbose && !ok {
                println!(
                    "  ✗ {}{}\n      escrit {:?}\n      pla {} {}{}\n      → {filled:?}\n      esperat {} (calien {:?})",
                    case.ask.instruction,
                    if one_tap { "  [a un toc]" } else { "" },
                    timings.calls.last().map(String::as_str).unwrap_or(""),
                    plan.consultes.join(","),
                    plan.filtre.as_deref().unwrap_or("null"),
                    if ran_badly { "  [sense resultat]" } else { "" },
                    case.expected,
                    case.needs
                );
            }
        }
        let n = cases.len();
        for list in [&mut times, &mut reading, &mut writing, &mut ahead] {
            list.sort();
        }
        prompt_tokens.sort();
        if how.words {
            println!("    amb un toc sobre una altra lectura del número: {tapped} més");
        }
        let mid = |list: &Vec<std::time::Duration>| list.get(list.len() / 2).copied().unwrap_or_default();
        println!(
            "{}: encerts {whole}/{n} ({:.1}%), tria les consultes {chose}/{n}, el router les ofereix {offered}/{n}, filtres sense resultat {invalid}, errors {failed}; càrrega {loaded:.1?}, mediana {:.2?} (llegir {:.2?}, dels quals abans de la pregunta {:.2?}; escriure {:.2?}), pitjor {:.2?}, tokens {}",
            path.file_name().unwrap().to_string_lossy(),
            100.0 * whole as f32 / n as f32,
            mid(&times),
            mid(&reading),
            mid(&ahead),
            mid(&writing),
            times.last().copied().unwrap_or_default(),
            prompt_tokens.get(prompt_tokens.len() / 2).copied().unwrap_or(0),
        );
        if !offered_count.is_empty() {
            println!("    consultes ofertes per pregunta: de {:?} a {:?}, mitjana {:.1}", offered_count.iter().min().unwrap(), offered_count.iter().max().unwrap(), offered_count.iter().sum::<usize>() as f32 / offered_count.len() as f32);
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            let line = |key: &str| status.lines().find(|l| l.starts_with(key)).map_or("?".to_string(), |l| l[key.len()..].trim().to_string());
            println!("    memòria màxima {} (anònima ara {})", line("VmHWM:"), line("RssAnon:"));
        }
        if by_kind.len() > 1 {
            let kinds: Vec<String> = by_kind.iter().map(|(k, (w, t))| format!("{k} {w}/{t}")).collect();
            println!("    per tipus: {}", kinds.join(", "));
        }
    }
    Ok(())
}
