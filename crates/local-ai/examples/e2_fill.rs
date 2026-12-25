//! E2/E3: how many fields does the filler get right, and how fast?
//! `cargo run --release --example e2_fill -- <cases.json> <filler.gguf>...`
//!
//! A cases file is either `{ today, reads, cases }`, the reads shared by
//! name, or `{ cases: [{ ask, results, needs, expected }] }`. `expected: null` means
//! writes with no grammar.

use std::{collections::BTreeMap, path::PathBuf, time::Instant};

use anyhow::Result;
use local_ai::{Ask, Calculator, Embedder, Filled, Filler, GrammarEngine, Query, Ran, Side, WorkedExample};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct SharedReads {
    today: String,
    date: String,
    reads: BTreeMap<String, SharedRead>,
    cases: Vec<SharedCase>,
}

#[derive(Deserialize)]
struct SharedRead {
    #[serde(default)]
    tool: String,
    description: String,
    result: Value,
}

#[derive(Deserialize)]
struct SharedCase {
    instruction: String,
    reads: Vec<String>,
    schema: Value,
    expected: Value,
}

#[derive(Deserialize)]
struct Flat {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    ask: Ask,
    results: BTreeMap<String, Value>,
    /// The queries the answer needs; the model may call others too.
    #[serde(default)]
    needs: Vec<String>,
    expected: Value,
    #[serde(default)]
    kind: String,
}

fn cases(json: &str) -> Result<Vec<Case>> {
    if !json.trim_start().starts_with('{')
        || json.lines().nth(1).is_some_and(|l| l.starts_with('{'))
    {
        return json
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| Ok(serde_json::from_str(l)?))
            .collect();
    }
    if let Ok(shared) = serde_json::from_str::<SharedReads>(json) {
        let queries: Vec<Query> = shared
            .reads
            .iter()
            .map(|(name, read)| Query {
                tool: read.tool.clone(),
                name: name.clone(),
                description: read.description.clone(),
            })
            .collect();
        let results = shared
            .reads
            .iter()
            .map(|(name, read)| (name.clone(), read.result.clone()))
            .collect::<BTreeMap<_, _>>();
        return Ok(shared
            .cases
            .into_iter()
            .map(|case| Case {
                ask: Ask {
                    today: shared.today.clone(),
                    date: shared.date.clone(),
                    instruction: case.instruction,
                    schema: case.schema,
                    queries: queries.clone(),
                    examples: Vec::new(),
                },
                results: results.clone(),
                needs: case.reads,
                expected: case.expected,
                kind: String::new(),
            })
            .collect());
    }
    Ok(serde_json::from_str::<Flat>(json)?.cases)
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
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 0.01
        }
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

/// Right fields and all fields: a case with no answer is one field, right
/// when the filler says the data isn't there.
fn score(expected: &Value, filled: &Filled) -> (usize, usize) {
    match (expected, filled) {
        (Value::Null, Filled::NotEnoughData) => (1, 1),
        (Value::Null, Filled::Answer(_)) => (0, 1),
        (Value::Object(fields), Filled::NotEnoughData) => (0, fields.len()),
        (Value::Object(fields), Filled::Answer(answer)) => {
            let right = fields
                .iter()
                .filter(|(key, value)| same(value, answer.get(key.as_str())))
                .count();
            (right, fields.len())
        }
        _ => (0, 1),
    }
}

/// The example with today and this week's Monday and Sunday in place.
fn dated(example: &WorkedExample, date: &str) -> WorkedExample {
    let mut example = example.clone();
    let connection = rusqlite::Connection::open_in_memory().expect("SQLite opens in memory");
    let day = |modifiers: &str| -> String {
        connection
            .query_row(&format!("SELECT date(?1{modifiers})"), [date], |row| row.get(0))
            .unwrap_or_default()
    };
    for (name, value) in [
        ("$avui", date.to_string()),
        ("$dilluns", day(", '-6 days', 'weekday 1'")),
        ("$diumenge", day(", 'weekday 0'")),
    ] {
        example.filter = example.filter.replace(&format!("\"{name}\""), name).replace(name, &format!("\"{value}\""));
    }
    example
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let cases_path = PathBuf::from(args.next().expect("a cases file"));
    let cases = cases(&std::fs::read_to_string(&cases_path)?)?;
    let threads: i32 = std::env::var("THREADS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(8);
    let limit: usize = std::env::var("LIMIT")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(usize::MAX);
    let verbose = std::env::var_os("VERBOSE").is_some();
    let cases: Vec<&Case> = cases.iter().take(limit).collect();
    // To check the scoring itself: answers by instruction, scored as if a
    // model had given them.
    let given_answers: Option<serde_json::Map<String, Value>> = match std::env::var_os("ANSWERS") {
        Some(path) => Some(serde_json::from_str(&std::fs::read_to_string(path)?)?),
        None => None,
    };
    for path in args.map(PathBuf::from) {
        let loading = Instant::now();
        let mut filler = Filler::load(&path, threads)?;
        filler.calculator = std::env::var("CALCULATOR").ok().and_then(|c| Calculator::named(&c)).unwrap_or(Calculator::Functions);
        if std::env::var("GRAMMAR").as_deref() == Ok("llguidance") {
            filler.engine = GrammarEngine::Llguidance;
        }
        // As on the phone: the router's model in memory too, and its time
        // counted in each answer's.
        let embedder = match std::env::var_os("EMBEDDER") {
            Some(path) => Some(Embedder::load(std::path::Path::new(&path), threads)?),
            None => None,
        };
        // The examples the tools bring, embedded once as the app would when
        // a tool is installed.
        let brought: Vec<WorkedExample> = match std::env::var_os("EXAMPLES") {
            Some(path) => serde_json::from_value(serde_json::from_str::<Value>(&std::fs::read_to_string(path)?)?["examples"].take())?,
            None => Vec::new(),
        };
        let brought_vectors = match &embedder {
            Some(embedder) if !brought.is_empty() => embedder.embed(Side::Query, &brought.iter().map(|e| e.question.as_str()).collect::<Vec<_>>())?,
            _ => Vec::new(),
        };
        let mut nearest_is_right = [0, 0];
        let mut offered_queries: Vec<usize> = Vec::new();
        let loaded = loading.elapsed();
        let (mut right, mut all, mut whole, mut failed, mut chose, mut offered) = (0, 0, 0, 0, 0, 0);
        let mut by_kind: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let mut times = Vec::new();
        let mut prompt_tokens = Vec::new();
        let (mut reading, mut writing, mut fixed) = (Vec::new(), Vec::new(), Vec::new());
        for case in &cases {
            let mut asked = Vec::new();
            let started = Instant::now();
            let mut ask = case.ask.clone();
            if let Some(embedder) = &embedder {
                let query = &embedder.embed(Side::Query, &[&case.ask.instruction])?[0];
                // As the engine does: only the queries of the tools closest to the
                // instruction, by name and what their queries say.
                if std::env::var_os("ROUTE").is_some() {
                    let mut tools: Vec<String> = Vec::new();
                    for q in &ask.queries {
                        if !tools.contains(&q.tool) {
                            tools.push(q.tool.clone());
                        }
                    }
                    let texts: Vec<String> = tools
                        .iter()
                        .map(|t| {
                            let said: Vec<&str> = ask.queries.iter().filter(|q| &q.tool == t).map(|q| q.description.as_str()).collect();
                            format!("{t}: {}", said.join(" "))
                        })
                        .collect();
                    let vectors = embedder.embed(Side::Passage, &texts.iter().map(String::as_str).collect::<Vec<_>>())?;
                    let kept: Vec<&String> = local_ai::nearest(query, &vectors, 4).into_iter().map(|i| &tools[i]).collect();
                    let closest: Vec<&WorkedExample> = local_ai::nearest(query, &brought_vectors, 6).into_iter().map(|i| &brought[i]).collect();
                    if let Some(first) = closest.first() {
                        nearest_is_right[0] += usize::from(case.needs.contains(&first.query));
                        nearest_is_right[1] += usize::from(case.needs.iter().all(|n| closest.iter().any(|e| &e.query == n)));
                    }
                    ask.queries.retain(|q| kept.contains(&&q.tool) || closest.iter().any(|e| e.query == q.name));
                    ask.examples = closest.into_iter().map(|e| dated(e, &case.ask.date)).collect();
                    // The small models never saw more than four queries in training.
                    if let Some(k) = std::env::var("ROUTE_QUERIES").ok().and_then(|k| k.parse::<usize>().ok()) {
                        let texts: Vec<String> = ask.queries.iter().map(|q| format!("{}: {}", q.tool, q.description)).collect();
                        let vectors = embedder.embed(Side::Passage, &texts.iter().map(String::as_str).collect::<Vec<_>>())?;
                        let keep: Vec<String> = local_ai::nearest(query, &vectors, k).into_iter().map(|i| ask.queries[i].name.clone()).collect();
                        ask.queries.retain(|q| keep.contains(&q.name));
                    }
                    offered_queries.push(ask.queries.len());
                    offered += usize::from(case.needs.iter().all(|n| ask.queries.iter().any(|q| &q.name == n)));
                }
            }
            let filled = match &given_answers {
                Some(answers) => Ok::<_, anyhow::Error>((
                    match answers.get(&case.ask.instruction) {
                        Some(Value::Null) | None => Filled::NotEnoughData,
                        Some(answer) => Filled::Answer(answer.clone()),
                    },
                    Default::default(),
                )),
                None => filler.ask(&ask, |query| {
                    asked.push(query.name.clone());
                    match case.results.get(&query.name) {
                        Some(result) => Ran::Result(result.clone()),
                        None => Ran::Refused,
                    }
                }),
            };
            times.push(started.elapsed());
            let fields = case.expected.as_object().map_or(1, |o| o.len());
            let (filled, timings) = match filled {
                Ok(filled) => filled,
                Err(error) => {
                    failed += 1;
                    all += fields;
                    println!("  ✗ {}: {error:#}", case.ask.instruction);
                    continue;
                }
            };
            prompt_tokens.push(timings.prompt_tokens);
            reading.push(timings.reading);
            fixed.push(timings.fixed);
            writing.push(timings.writing);
            chose += usize::from(case.needs.iter().all(|n| asked.contains(n)));
            let (r, a) = score(&case.expected, &filled);
            right += r;
            all += a;
            whole += usize::from(r == a);
            let kind = by_kind.entry(case.kind.as_str()).or_default();
            kind.0 += usize::from(r == a);
            kind.1 += 1;
            if verbose || r < a {
                println!(
                    "  {} [{}] {}\n      crides {:?} (calien {:?})\n      → {filled:?}\n      esperat {}",
                    if r == a { "✓" } else { "✗" },
                    case.kind,
                    case.ask.instruction,
                    timings.calls,
                    case.needs,
                    case.expected
                );
            }
        }
        times.sort();
        prompt_tokens.sort();
        let n = cases.len();
        println!(
            "{}: camps correctes {right}/{all} ({:.1}%), casos sencers {whole}/{n} ({:.1}%), consultes necessàries cridades {chose}/{n}, errors {failed}; càrrega {loaded:?}, mediana {:?}, pitjor {:?}, tokens mediana {} ({threads} fils, {:?}, {:?})",
            path.file_name().unwrap().to_string_lossy(),
            100.0 * right as f32 / all as f32,
            100.0 * whole as f32 / n as f32,
            times[n / 2],
            times[n - 1],
            prompt_tokens
                .get(prompt_tokens.len() / 2)
                .copied()
                .unwrap_or(0),
            filler.calculator,
            filler.engine,
        );
        reading.sort();
        fixed.sort();
        if !fixed.is_empty() {
            println!("    part fixa: la primera {:?}, mediana {:?}", fixed[fixed.len() - 1], fixed[fixed.len() / 2]);
        }
        writing.sort();
        if !reading.is_empty() {
            println!(
                "    mediana llegint el prompt {:?}, escrivint {:?}",
                reading[reading.len() / 2],
                writing[writing.len() / 2]
            );
        }
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            let line = |key: &str| {
                status
                    .lines()
                    .find(|l| l.starts_with(key))
                    .map_or("?".to_string(), |l| l[key.len()..].trim().to_string())
            };
            println!(
                "    memòria màxima del procés {} (ara: anònima {}, de fitxers {})",
                line("VmHWM:"),
                line("RssAnon:"),
                line("RssFile:")
            );
        }
        if std::env::var_os("ROUTE").is_some() {
            println!("    el router ofereix les consultes necessàries {offered}/{n}; consultes ofertes per pregunta: mín {:?}, màx {:?}", offered_queries.iter().min(), offered_queries.iter().max());
            if !brought.is_empty() {
                println!("    exemples: el més semblant és de la consulta bona {}/{n}, entre els 6 hi són totes {}/{n}", nearest_is_right[0], nearest_is_right[1]);
            }
        }
        if by_kind.len() > 1 {
            let kinds: Vec<String> = by_kind
                .iter()
                .map(|(k, (w, t))| format!("{k} {w}/{t}"))
                .collect();
            println!("    per tipus: {}", kinds.join(", "));
        }
    }
    Ok(())
}
