//! `ask` in one step: the model never reads the tools' records or writes
//! the answer. It is told what each query's fields hold, and writes which
//! queries to read and one jq filter over them; the engine runs the filter
//! and what comes out, held to the schema, is the answer. A value can't be
//! made up, and the prompt doesn't grow with the data.

use std::{collections::BTreeMap, num::NonZeroU32, time::Instant};

use anyhow::{Context, Result, anyhow};
use llama_cpp_2::{context::params::LlamaContextParams, llama_batch::LlamaBatch, sampling::LlamaSampler};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Filled, Filler, Format, Timings};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanAsk {
    /// Today, YYYY-MM-DD.
    pub date: String,
    pub instruction: String,
    pub schema: Value,
    pub queries: Vec<Offered>,
}

/// A query the model may read, with its records: the prompt only says what
/// their fields hold.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offered {
    pub name: String,
    pub tool: String,
    pub description: String,
    pub records: Vec<Value>,
}

/// What the model writes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub consultes: Vec<String>,
    pub filtre: Option<String>,
}

const SYSTEM: &str = "Respons preguntes sobre les dades d'unes eines escrivint un filtre jq. L'entrada del filtre és un objecte amb la llista de registres de cada consulta que triïs, i la seva sortida ha de ser l'objecte de la resposta. Si cap consulta té la informació, el filtre és null.";

// jq's own leaves "È" as it is, so "Èlia" would never be "èlia": here it
// also lowers the accented capitals of Latin-1, which are Catalan's.
const LOWERCASE_WITH_ACCENTS: &str = "def ascii_downcase: explode | map(if (. >= 65 and . <= 90) or (. >= 192 and . <= 222 and . != 215) then . + 32 else . end) | implode;";

const SHOWN_VALUES: usize = 12;
const SHOWN_VALUE_CHARS: usize = 40;
const MAX_PLAN_TOKENS: usize = 224;
const DECIDING_TOKENS: usize = 8;

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().filter(|c| c.is_ascii_digit()).count() == 8
}

/// What a field holds across the records, in a few words.
fn hint(values: &[&Value]) -> String {
    let texts: Vec<&str> = values.iter().filter_map(|v| v.as_str()).collect();
    if !values.is_empty() && texts.len() == values.len() {
        if texts.iter().all(|t| is_date(t)) {
            let (first, last) = (texts.iter().min().unwrap(), texts.iter().max().unwrap());
            return format!("data, de {first} a {last}");
        }
        return format!("text ({})", distinct(texts.iter().map(|t| t.to_string())));
    }
    if values.iter().all(|v| v.is_number()) && !values.is_empty() {
        let numbers: Vec<f64> = values.iter().filter_map(|v| v.as_f64()).collect();
        let (low, high) = (numbers.iter().cloned().fold(f64::MAX, f64::min), numbers.iter().cloned().fold(f64::MIN, f64::max));
        return format!("número, de {low} a {high}");
    }
    if values.iter().all(|v| v.is_boolean()) && !values.is_empty() {
        return "true o false".to_string();
    }
    if values.iter().all(|v| v.is_array()) && !values.is_empty() {
        let items = values.iter().flat_map(|v| v.as_array().unwrap()).map(|item| match item {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        });
        return format!("llista de textos ({})", distinct(items));
    }
    "valor".to_string()
}

fn distinct(values: impl Iterator<Item = String>) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut more = false;
    for value in values {
        let short: String = value.chars().take(SHOWN_VALUE_CHARS).collect();
        if seen.contains(&short) {
            continue;
        }
        if seen.len() == SHOWN_VALUES {
            more = true;
            break;
        }
        seen.push(short);
    }
    format!("{}{}", seen.join(" | "), if more { " | …" } else { "" })
}

// Days since 1970-01-01, and back: the prompt says the days a question may
// mean, since the model can't count them.
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn date_of(day: i64) -> String {
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn dates(today: &str) -> String {
    let Some(day) = day_number(today) else {
        return format!("avui {today}");
    };
    const WEEKDAYS: [&str; 7] = ["dijous", "divendres", "dissabte", "diumenge", "dilluns", "dimarts", "dimecres"];
    let weekday = day.rem_euclid(7) as usize;
    let monday = day - ((weekday + 3) % 7) as i64;
    let first = format!("{}-01", &today[..7]);
    let mut last = day;
    while date_of(last + 1)[..7] == today[..7] {
        last += 1;
    }
    format!(
        "avui {today} ({}), ahir {}, demà {}; aquesta setmana de {} a {}; la setmana passada de {} a {}; la setmana que ve de {} a {}; aquest mes de {first} a {}",
        WEEKDAYS[weekday],
        date_of(day - 1),
        date_of(day + 1),
        date_of(monday),
        date_of(monday + 6),
        date_of(monday - 7),
        date_of(monday - 1),
        date_of(monday + 7),
        date_of(monday + 13),
        date_of(last),
    )
}

fn answer_shape(schema: &Value) -> String {
    let empty = Map::new();
    let properties = schema.get("properties").and_then(Value::as_object).unwrap_or(&empty);
    let fields: Vec<String> = properties
        .iter()
        .map(|(key, kind)| {
            let said = match kind.get("type").and_then(Value::as_str) {
                Some("integer") => "enter",
                Some("number") => "número",
                Some("boolean") => "true o false",
                Some("array") => "llista de textos",
                _ if kind.get("description").and_then(Value::as_str).is_some_and(|d| d.contains("AAAA")) => "data AAAA-MM-DD",
                _ => "text",
            };
            format!("{key}: {said}")
        })
        .collect();
    format!("{{{}}}", fields.join(", "))
}

impl Offered {
    /// The query as a prompt says it: what it returns, and what each field
    /// of its records holds.
    pub(crate) fn said(&self) -> String {
        let mut fields: Vec<String> = Vec::new();
        for name in self.field_names() {
            let values: Vec<&Value> = self.records.iter().filter_map(|r| r.get(name.as_str())).collect();
            fields.push(format!("{name}: {}", hint(&values)));
        }
        format!("- {} ({}): {}\n  {}\n", self.name, self.tool, self.description, fields.join("; "))
    }

    pub(crate) fn field_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for record in self.records.iter().filter_map(Value::as_object) {
            for key in record.keys() {
                if !names.contains(key) {
                    names.push(key.clone());
                }
            }
        }
        names
    }
}

/// The prompt in a model's chat format, up to where the model writes.
pub fn chat(format: Format, system: &str, user: &str) -> String {
    match format {
        Format::Qwen => format!("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"),
        Format::Lfm => format!("<|startoftext|><|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n"),
        Format::FunctionGemma => format!("<bos><start_of_turn>user\n{system}\n\n{user}<end_of_turn>\n<start_of_turn>model\n"),
        Format::Gemma4 => format!("<bos><|turn>system\n{system}<turn|>\n<|turn>user\n{user}<turn|>\n<|turn>model\n"),
    }
}

impl PlanAsk {
    /// Everything the model reads, up to where it writes its plan.
    pub fn prompt(&self, format: Format) -> String {
        self.prompt_in(format, false)
    }

    /// The prompt for a plan in jq, or in the words of `crate::words`.
    pub fn prompt_in(&self, format: Format, words: bool) -> String {
        self.prompt_with(format, if words { crate::words::SYSTEM } else { SYSTEM })
    }

    /// The prompt under any instructions: the queries, the dates, the shape
    /// of the answer and the question are said the same way whatever the
    /// model is to write.
    pub fn prompt_with(&self, format: Format, system: &str) -> String {
        let mut user = String::from("Consultes:\n");
        for query in &self.queries {
            user.push_str(&query.said());
        }
        user.push_str(&format!(
            "Dates: {}\nResposta: {}\nPregunta: {}",
            dates(&self.date),
            answer_shape(&self.schema),
            self.instruction.trim()
        ));
        chat(format, system, &user)
    }

    /// What the model may write until it has said which queries it reads:
    /// one or two of those offered, or none when `may_decline`. The filter
    /// is held by `filter_grammar` once they are known: one grammar for
    /// every choice at once made each token several times slower to check.
    fn choosing_grammar(&self, may_decline: bool) -> String {
        let queries: Vec<String> = self.queries.iter().map(|q| format!("\"\\\"{}\\\"\"", q.name)).collect();
        let decline = if may_decline { " | \"],\\\"filtre\\\":null\"" } else { "" };
        format!(
            "root ::= \"{{\\\"consultes\\\":[\" (query (\",\" query)? \"],\\\"filtre\\\":\\\"\" char* \"\\\"\"{decline}) \"}}\"\nquery ::= {}\nchar ::= [^\"\\\\\\x00-\\x1F] | \"\\\\\" [\"\\\\/bfnrt]\n",
            queries.join(" | ")
        )
    }

    /// The whole plan for the queries `chosen`: inside the filter a `.name`
    /// may only be one of them or a field their records have. A field the
    /// model made up, or took from another query, would silently match
    /// nothing.
    fn filter_grammar(&self, chosen: &[String]) -> String {
        let mut names: Vec<&str> = Vec::new();
        for query in self.queries.iter().filter(|q| chosen.contains(&q.name)) {
            names.push(&query.name);
            for record in query.records.iter().filter_map(Value::as_object) {
                for key in record.keys() {
                    if !names.contains(&key.as_str()) {
                        names.push(key);
                    }
                }
            }
        }
        let listed: Vec<String> = chosen.iter().map(|name| format!("\\\"{name}\\\"")).collect();
        let names: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
        // Three places in a filter: anywhere, right after a dot, and right
        // after a name, which must end there.
        format!(
            concat!(
                "root ::= \"{{\\\"consultes\\\":[{listed}],\\\"filtre\\\":\\\"\" anywhere \"}}\"\n",
                "anywhere ::= \"\\\"\" | word anywhere | other anywhere | \".\" dotted\n",
                "dotted ::= ({names}) named | [0-9] anywhere | other anywhere | \"\\\"\"\n",
                "named ::= \"\\\"\" | other anywhere | \".\" dotted\n",
                "word ::= [a-zA-Z0-9_]\n",
                "other ::= [^a-zA-Z0-9_.\"\\\\\\x00-\\x1F] | \"\\\\\" [\"\\\\/bfnrt]\n",
            ),
            listed = listed.join(","),
            names = names.join(" | "),
        )
    }
}

impl Plan {
    /// The plan as the model writes it, and what ends its turn.
    pub fn written(&self, format: Format) -> String {
        format!("{}{}", json!({ "consultes": self.consultes, "filtre": self.filtre }), turn_end(format))
    }

    /// Runs the filter over the queries it names, which `run` gives (or
    /// refuses), and holds what comes out to the schema.
    pub fn answer(&self, schema: &Value, run: impl FnMut(&str) -> Option<Value>) -> Filled {
        match self.shaped(schema, run) {
            Shaped::Answer(answer) => Filled::Answer(answer),
            Shaped::Nothing | Shaped::Misshapen => Filled::NotEnoughData,
        }
    }

    fn shaped(&self, schema: &Value, mut run: impl FnMut(&str) -> Option<Value>) -> Shaped {
        let Some(filter) = &self.filtre else {
            return Shaped::Nothing;
        };
        let mut input = Map::new();
        let mut filter = filter.clone();
        for name in &self.consultes {
            match run(name) {
                Some(records) => input.insert(name.clone(), records),
                None => return Shaped::Nothing,
            };
        }
        if std::env::var_os("LOCAL_AI_NO_GROUNDING").is_none() {
            filter = grounded(&filter, &input);
        }
        let out = crate::calculator::run_jq(&format!("{LOWERCASE_WITH_ACCENTS} {filter}"), &Value::Object(input));
        let (Some(out), Some(properties)) = (out.as_object(), schema.get("properties").and_then(Value::as_object)) else {
            return if out.is_null() { Shaped::Nothing } else { Shaped::Misshapen };
        };
        let mut answer = Map::new();
        for (key, kind) in properties {
            let kind = kind.get("type").and_then(Value::as_str);
            let value = match (out.get(key), kind) {
                (Some(Value::Null), _) => return Shaped::Nothing,
                (None, _) => return Shaped::Misshapen,
                (Some(value), Some(kind)) if !is_a(value, kind) => return Shaped::Misshapen,
                (Some(Value::Number(n)), Some("integer")) if n.as_f64().is_some_and(|x| x.fract() == 0.0) => json!(n.as_f64().unwrap() as i64),
                (Some(Value::Number(n)), _) if n.is_f64() => json!((n.as_f64().unwrap() * 100.0).round() / 100.0),
                (Some(value), _) => value.clone(),
            };
            answer.insert(key.clone(), value);
        }
        Shaped::Answer(Value::Object(answer))
    }
}

/// What ends the model's turn after its plan.
pub fn turn_end(format: Format) -> &'static str {
    match format {
        Format::Qwen | Format::Lfm => "<|im_end|>\n",
        Format::FunctionGemma => "<end_of_turn>\n",
        Format::Gemma4 => "<turn|>\n",
    }
}

enum Shaped {
    Answer(Value),
    /// The filter ran and found nothing to answer with.
    Nothing,
    /// The filter failed, or what it gave is not what was asked for: a text
    /// where a number goes, a missing field. Worth writing again.
    Misshapen,
}

fn is_a(value: &Value, kind: &str) -> bool {
    match kind {
        "integer" | "number" => value.is_number(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        _ => true,
    }
}

/// The filter with each text it compares a field to put as the records have
/// it, when the model wrote it nearly: `(.habit | ascii_downcase) == "aigua"`
/// where the only habit with that word is "beure aigua". Left alone when the
/// text is there as written, or when more than one value could be meant.
fn grounded(filter: &str, input: &Map<String, Value>) -> String {
    const COMPARED: &str = " | ascii_downcase) == \"";
    let mut out = String::new();
    let mut rest = filter;
    while let Some(at) = rest.find(COMPARED) {
        let (before, after) = rest.split_at(at + COMPARED.len());
        out.push_str(before);
        rest = after;
        let Some(end) = rest.find('"') else { break };
        let written = &rest[..end];
        let field = before[..at].rsplit('.').next().unwrap_or_default();
        let mut values: Vec<String> = Vec::new();
        for record in input.values().filter_map(Value::as_array).flatten() {
            let texts: Vec<&str> = match record.get(field) {
                Some(Value::String(text)) => vec![text],
                Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            for text in texts {
                let lower = text.to_lowercase();
                if !values.contains(&lower) {
                    values.push(lower);
                }
            }
        }
        let near: Vec<&String> = values.iter().filter(|v| v.contains(written) || written.contains(v.as_str())).collect();
        match near.as_slice() {
            [only] if !written.is_empty() && !values.iter().any(|v| v == written) => out.push_str(&only.replace('\\', "\\\\").replace('"', "\\\"")),
            _ => out.push_str(written),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// How a plan is come to.
#[derive(Clone, Copy, Debug)]
pub struct Planning {
    /// When the model says no query holds the answer and it was less sure
    /// of that than this (0 to 1), it is made to choose a query.
    pub sure_to_decline: f32,
    /// With more than one, further plans are sampled from the same reading
    /// of the prompt, each is run, and the answer most of them give wins.
    pub votes: usize,
    pub temperature: f32,
    /// How many times a plan is written again when its answer can't be
    /// what was asked for.
    pub repairs: usize,
    /// Keeps, for each token of the plan, how likely the model held it and
    /// what it held next likeliest: to see whether its doubt shows.
    pub trace: bool,
    /// The plan is written in the words of `crate::words`, not in jq.
    pub words: bool,
}

impl Default for Planning {
    fn default() -> Self {
        Planning { sure_to_decline: 0.0, votes: 1, temperature: 0.7, repairs: 3, trace: false, words: false }
    }
}

/// What the model wrote as a plan, and how sure it was of its first tokens.
struct Written {
    plan: Plan,
    text: String,
    sure: f32,
    steps: Vec<crate::Step>,
}

struct Reading<'a> {
    ctx: llama_cpp_2::context::LlamaContext<'a>,
    last: llama_cpp_2::token::LlamaToken,
    length: i32,
}

impl Filler {
    /// The plan and the answer it gives over the offered queries' records.
    pub fn plan(&self, ask: &PlanAsk, how: Planning) -> Result<(Plan, Filled, Timings)> {
        let mut timings = Timings::default();
        let started = Instant::now();
        let tokens = self.model.vocab().tokenize(ask.prompt_in(self.format, how.words).as_bytes(), false, true);
        // No larger than this ask needs: the context is most of what a
        // small model takes in memory besides its weights.
        let context = ((tokens.len() + MAX_PLAN_TOKENS).div_ceil(128) * 128) as u32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(context))
            .with_n_batch(context)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(crate::backend(), params)?;
        let (last, before) = tokens.split_last().context("an empty prompt")?;
        // The queries and the dates come before the question and don't
        // depend on it: an engine can have read them before anyone asks.
        let unasked = PlanAsk { instruction: String::new(), schema: Value::Null, ..ask.clone() };
        let unasked = self.model.vocab().tokenize(unasked.prompt_in(self.format, how.words).as_bytes(), false, true);
        let ahead = before.iter().zip(&unasked).take_while(|(a, b)| a == b).count();
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (from, until) in [(0, ahead), (ahead, before.len())] {
            batch.clear();
            for (i, token) in before.iter().enumerate().take(until).skip(from) {
                batch.add(*token, i as i32, &[0], false)?;
            }
            if until > from {
                ctx.decode(&mut batch)?;
            }
            if until == ahead {
                timings.fixed = started.elapsed();
            }
        }
        let mut reading = Reading { ctx, last: *last, length: tokens.len() as i32 };
        self.read_last(&mut reading)?;
        timings.prompt_tokens = tokens.len();
        timings.reading = started.elapsed();

        let started = Instant::now();
        let answer_of = |plan: &Plan| plan.answer(&ask.schema, |name| ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone())));
        let mut may_decline = true;
        let mut first = self.write(&mut reading, ask, how.words, may_decline, None, how.sure_to_decline > 0.0, how.trace)?;
        timings.sure = first.sure;
        if first.plan.filtre.is_none() && first.sure < how.sure_to_decline {
            may_decline = false;
            self.rewind(&mut reading)?;
            first = self.write(&mut reading, ask, how.words, may_decline, None, false, how.trace)?;
        }
        timings.calls.push(first.text.clone());
        let shaped_of = |plan: &Plan| plan.shaped(&ask.schema, |name| ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone())));
        // A plan whose answer can't be what was asked for is written again,
        // sampled, until one fits.
        for repair in 0..how.repairs {
            if !matches!(shaped_of(&first.plan), Shaped::Misshapen) {
                break;
            }
            self.rewind(&mut reading)?;
            first = self.write(&mut reading, ask, how.words, may_decline, Some((how.temperature, 1000 + repair as u64)), false, how.trace)?;
            timings.calls.push(first.text.clone());
        }
        timings.steps = std::mem::take(&mut first.steps);
        let mut chosen = (first.plan.clone(), answer_of(&first.plan));
        if how.votes > 1 {
            // A plan whose filter ran and gave nothing doesn't vote.
            let voted = |plan: &Plan, filled: &Filled| plan.filtre.is_none() || *filled != Filled::NotEnoughData;
            let mut answers: Vec<(Plan, Filled, usize)> = Vec::new();
            let mut cast = |plan: Plan, filled: Filled| {
                if !voted(&plan, &filled) {
                    return;
                }
                match answers.iter_mut().find(|(_, held, _)| *held == filled) {
                    Some(same) => same.2 += 1,
                    None => answers.push((plan, filled, 1)),
                }
            };
            cast(chosen.0.clone(), chosen.1.clone());
            for vote in 1..how.votes {
                self.rewind(&mut reading)?;
                if let Ok(written) = self.write(&mut reading, ask, how.words, may_decline, Some((how.temperature, vote as u64)), false, false) {
                    timings.calls.push(written.text.clone());
                    let filled = answer_of(&written.plan);
                    cast(written.plan, filled);
                }
            }
            // The first to reach the most votes: the greedy plan's answer on a tie.
            let most = answers.iter().map(|(_, _, votes)| *votes).max().unwrap_or(0);
            timings.agreed = (most, answers.iter().map(|(_, _, votes)| *votes).sum());
            if let Some((plan, filled, _)) = answers.into_iter().find(|(_, _, votes)| *votes == most) {
                chosen = (plan, filled);
            }
        }
        timings.writing = started.elapsed();
        Ok((chosen.0, chosen.1, timings))
    }

    fn read_last(&self, reading: &mut Reading) -> Result<()> {
        let mut batch = LlamaBatch::new(1, 1);
        batch.add(reading.last, reading.length - 1, &[0], true)?;
        reading.ctx.decode(&mut batch)?;
        Ok(())
    }

    fn rewind(&self, reading: &mut Reading) -> Result<()> {
        // Only what was written is dropped: a copy of the read prompt would
        // cost as much memory again as reading it did.
        if !reading.ctx.clear_kv_cache_seq(Some(0), Some(reading.length as u32 - 1), None)? {
            return Err(anyhow!("this model can't write again from where the prompt ends"));
        }
        self.read_last(reading)
    }

    /// One plan from where the prompt ends: the likeliest, or sampled.
    fn write(&self, reading: &mut Reading, ask: &PlanAsk, words: bool, may_decline: bool, sampled: Option<(f32, u64)>, measure: bool, trace: bool) -> Result<Written> {
        let sampler = |grammar: String| LlamaSampler::grammar(&self.model, &grammar, "root").map_err(|error| anyhow!("the grammar is refused: {error:?}"));
        let mut grammar = sampler(if words { crate::words::choosing_grammar(ask, may_decline) } else { ask.choosing_grammar(may_decline) })?;
        let mut choosing = true;
        let mut written = Vec::new();
        let mut random = sampled.map(|(_, seed)| seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut position = reading.length;
        let mut batch = LlamaBatch::new(1, 1);
        let mut out = Vec::new();
        let mut sure = 1.0f32;
        let mut steps = Vec::new();
        for step in 0..MAX_PLAN_TOKENS {
            let likeliest = if trace { likeliest_allowed(&reading.ctx, &mut grammar) } else { Vec::new() };
            let token = match (sampled, random.as_mut()) {
                (Some((temperature, _)), Some(state)) => sample_token(&reading.ctx, &mut grammar, temperature, state),
                _ => crate::next_token(&reading.ctx, 0, Some(&mut grammar)),
            };
            // Which queries, or none, is decided in the first tokens: how
            // likely the model held the one it wrote, among those allowed.
            if measure && step < DECIDING_TOKENS {
                let mut allowed = reading.ctx.token_data_array_ith(0);
                allowed.apply_sampler(&mut grammar);
                let top = allowed.data.iter().map(|t| t.logit()).fold(f32::MIN, f32::max);
                let total: f32 = allowed.data.iter().map(|t| (t.logit() - top).exp()).sum();
                let held = allowed.data.iter().find(|t| t.id() == token).map_or(0.0, |t| (t.logit() - top).exp() / total);
                sure = sure.min(held);
            }
            grammar.accept(token);
            if self.model.vocab().is_eog(token) {
                break;
            }
            if trace {
                let piece = |token| String::from_utf8_lossy(&self.model.vocab().token_to_piece(token, true, None)).into_owned();
                let held = likeliest.iter().find(|(t, _)| *t == token).map_or(0.0, |(_, p)| *p);
                let other = likeliest.iter().filter(|(t, _)| *t != token).max_by(|a, b| a.1.total_cmp(&b.1));
                steps.push(crate::Step { piece: piece(token), held, other: other.map_or(String::new(), |(t, _)| piece(*t)), other_held: other.map_or(0.0, |(_, p)| *p) });
            }
            written.push(token);
            out.extend(self.model.vocab().token_to_piece(token, true, None));
            // The queries are chosen once their list closes: from there the
            // filter is held to their fields.
            if let (true, Some(closed)) = (choosing, out.iter().position(|b| *b == if words { b'\n' } else { b']' })) {
                choosing = false;
                let listed = String::from_utf8_lossy(&out[..closed]);
                let chosen: Vec<String> = match words {
                    true => listed.trim_start_matches("llegeix ").split(", ").map(str::to_string).collect(),
                    false => listed.split('"').skip(3).step_by(2).map(str::to_string).collect(),
                };
                if !chosen.is_empty() {
                    let mut held = sampler(if words { crate::words::plan_grammar(ask, &chosen) } else { ask.filter_grammar(&chosen) })?;
                    if written.iter().all(|token| held.try_accept(*token).is_ok()) {
                        grammar = held;
                    }
                }
            }
            batch.clear();
            batch.add(token, position, &[0], true)?;
            position += 1;
            reading.ctx.decode(&mut batch)?;
        }
        let text = String::from_utf8_lossy(&out).into_owned();
        let plan = match words {
            true => crate::words::compile(&text).with_context(|| format!("not a plan: {text}"))?,
            false => serde_json::from_str(text.trim()).with_context(|| format!("not a plan: {text}"))?,
        };
        Ok(Written { plan, text, sure, steps })
    }
}

/// The likeliest few tokens the grammar allows, with how likely each is
/// among them.
pub(crate) fn likeliest_allowed(ctx: &llama_cpp_2::context::LlamaContext, grammar: &mut LlamaSampler) -> Vec<(llama_cpp_2::token::LlamaToken, f32)> {
    use llama_cpp_2::token::{LlamaToken, data::LlamaTokenData, data_array::LlamaTokenDataArray};
    const LIKELIEST: usize = 24;
    let logits = ctx.get_logits_ith(0);
    let mut order: Vec<usize> = (0..logits.len()).collect();
    order.select_nth_unstable_by(LIKELIEST, |a, b| logits[*b].total_cmp(&logits[*a]));
    let allowed: Vec<usize> = order[..LIKELIEST]
        .iter()
        .copied()
        .filter(|i| {
            let mut alone = LlamaTokenDataArray::new(vec![LlamaTokenData::new(LlamaToken(*i as i32), logits[*i], 0.0)], false);
            alone.apply_sampler(grammar);
            alone.data[0].logit().is_finite()
        })
        .collect();
    let top = allowed.iter().map(|i| logits[*i]).fold(f32::MIN, f32::max);
    let total: f32 = allowed.iter().map(|i| (logits[*i] - top).exp()).sum();
    allowed.iter().map(|i| (LlamaToken(*i as i32), (logits[*i] - top).exp() / total)).collect()
}

/// A token drawn from the likeliest few, which the grammar is asked about
/// one at a time: asking it about the whole vocabulary is what is slow.
fn sample_token(ctx: &llama_cpp_2::context::LlamaContext, grammar: &mut LlamaSampler, temperature: f32, random: &mut u64) -> llama_cpp_2::token::LlamaToken {
    use llama_cpp_2::token::{LlamaToken, data::LlamaTokenData, data_array::LlamaTokenDataArray};
    const LIKELIEST: usize = 24;
    let logits = ctx.get_logits_ith(0);
    let mut order: Vec<usize> = (0..logits.len()).collect();
    order.select_nth_unstable_by(LIKELIEST, |a, b| logits[*b].total_cmp(&logits[*a]));
    let mut few: Vec<usize> = order[..LIKELIEST].to_vec();
    while !few.is_empty() {
        let top = few.iter().map(|i| logits[*i]).fold(f32::MIN, f32::max);
        let weights: Vec<f32> = few.iter().map(|i| ((logits[*i] - top) / temperature).exp()).collect();
        *random ^= *random << 13;
        *random ^= *random >> 7;
        *random ^= *random << 17;
        let mut at = (*random >> 11) as f32 / (1u64 << 53) as f32 * weights.iter().sum::<f32>();
        let mut pick = few.len() - 1;
        for (i, weight) in weights.iter().enumerate() {
            if at < *weight {
                pick = i;
                break;
            }
            at -= weight;
        }
        let token = LlamaToken(few[pick] as i32);
        let mut alone = LlamaTokenDataArray::new(vec![LlamaTokenData::new(token, logits[few[pick]], 0.0)], false);
        alone.apply_sampler(grammar);
        if alone.data[0].logit().is_finite() {
            return token;
        }
        few.remove(pick);
    }
    crate::next_token(ctx, 0, Some(grammar))
}

/// The texts a query's records hold, each once: what the router reads
/// besides the description.
pub fn values_of(query: &Offered) -> String {
    let texts = query.records.iter().filter_map(Value::as_object).flat_map(|record| record.values()).flat_map(|value| match value {
        Value::String(text) if !is_date(text) => vec![text.clone()],
        Value::Array(items) => items.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    });
    let mut seen: Vec<String> = Vec::new();
    for text in texts {
        if !seen.contains(&text) && seen.len() < 40 {
            seen.push(text);
        }
    }
    seen.join(", ")
}

/// The names of the tools among `queries`, each once, in order.
pub fn tools(queries: &[Offered]) -> Vec<String> {
    let mut seen = BTreeMap::new();
    let mut names = Vec::new();
    for query in queries {
        if seen.insert(query.tool.clone(), ()).is_none() {
            names.push(query.tool.clone());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_days_a_question_may_mean_are_worked_out_from_today() {
        assert_eq!(
            dates("2026-12-21"),
            "avui 2026-12-21 (dilluns), ahir 2026-12-20, demà 2026-12-22; aquesta setmana de 2026-12-21 a 2026-12-27; la setmana passada de 2026-12-14 a 2026-12-20; la setmana que ve de 2026-12-28 a 2027-01-03; aquest mes de 2026-12-01 a 2026-12-31"
        );
        assert!(dates("2027-03-04").starts_with("avui 2027-03-04 (dijous), ahir 2027-03-03, demà 2027-03-05; aquesta setmana de 2027-03-01 a 2027-03-07"));
        assert!(dates("2028-02-10").ends_with("aquest mes de 2028-02-01 a 2028-02-29"));
    }

    #[test]
    fn the_answer_is_what_the_filter_gives_held_to_the_schema() {
        let schema = json!({ "type": "object", "properties": { "euros": { "type": "number" }, "vegades": { "type": "integer" } } });
        let records = json!([{ "concepte": "Internet", "euros": 35.1 }, { "concepte": "internet", "euros": 20.25 }, { "concepte": "Llum", "euros": 91 }]);
        let plan = Plan {
            consultes: vec!["pagaments".into()],
            filtre: Some(r#"[.pagaments[] | select((.concepte | ascii_downcase) == "internet")] | {euros: (map(.euros) | add), vegades: length, altres: 1}"#.into()),
        };
        assert_eq!(plan.answer(&schema, |_| Some(records.clone())), Filled::Answer(json!({ "euros": 55.35, "vegades": 2 })));
        let accented = Plan { consultes: vec!["p".into()], filtre: Some(r#"{euros: ([.p[] | select((.qui | ascii_downcase) == "èlia") | .euros] | add), vegades: 1}"#.into()) };
        assert_eq!(accented.answer(&schema, |_| Some(json!([{ "qui": "Èlia", "euros": 4 }, { "qui": "ÀNGEL", "euros": 1 }]))), Filled::Answer(json!({ "euros": 4, "vegades": 1 })));
        let nothing = Plan { consultes: vec!["pagaments".into()], filtre: Some("first(.pagaments[] | select(.concepte == \"Gas\")) | {euros: .euros, vegades: 1}".into()) };
        assert_eq!(nothing.answer(&schema, |_| Some(records.clone())), Filled::NotEnoughData);
        assert_eq!(Plan { consultes: vec![], filtre: None }.answer(&schema, |_| None), Filled::NotEnoughData);
    }

    #[test]
    fn a_text_written_nearly_is_put_as_the_records_have_it() {
        let input = json!({ "habits": [{ "habit": "Beure aigua", "amb": ["Pau"] }, { "habit": "córrer" }, { "habit": "Córrer de nit" }] });
        let input = input.as_object().unwrap();
        let nearly = r#"[.habits[] | select((.habit | ascii_downcase) == "aigua")]"#;
        assert_eq!(grounded(nearly, input), r#"[.habits[] | select((.habit | ascii_downcase) == "beure aigua")]"#);
        let exact = r#"[.habits[] | select((.habit | ascii_downcase) == "córrer")]"#;
        assert_eq!(grounded(exact, input), exact);
        let two_could_be = r#"[.habits[] | select((.habit | ascii_downcase) == "córr")]"#;
        assert_eq!(grounded(two_could_be, input), two_could_be);
        let in_a_list = r#"any(.amb[]; ascii_downcase == "pau")"#;
        assert_eq!(grounded(in_a_list, input), in_a_list);
    }

    #[test]
    fn a_field_is_said_by_what_it_holds() {
        assert_eq!(hint(&[&json!("2026-12-02"), &json!("2026-11-20")]), "data, de 2026-11-20 a 2026-12-02");
        assert_eq!(hint(&[&json!("Pau"), &json!("Marta"), &json!("Pau")]), "text (Pau | Marta)");
        assert_eq!(hint(&[&json!(3), &json!(10.5)]), "número, de 3 a 10.5");
        assert_eq!(hint(&[&json!(["Pau", "Clara"]), &json!(["Pau"])]), "llista de textos (Pau | Clara)");
    }
}
