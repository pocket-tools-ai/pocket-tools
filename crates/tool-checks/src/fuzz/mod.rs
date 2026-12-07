use std::collections::{BTreeMap, HashSet};

use sandbox::{Sandbox, SandboxError};
use schema::SchemaValidator;
use serde_json::{Value, json};
use tool::{Op, RulesRejection, Tool};

mod generate;

use generate::PayloadGenerator;
use rand::{RngExt, SeedableRng, seq::IndexedRandom};
use rand_chacha::ChaCha8Rng;
use referencing::{Draft, Registry};

use crate::{accepted::Accepted, checks::defined_op_types, refs};

const MAX_EXAMPLE_CHARS: usize = 200;
const NOT_EMPTY: &str = "picks only from lists that have something";
// Only names the schema while its $refs are looked up.
const SCHEMA_URI: &str = "urn:einesdebutxaca:schema";

#[derive(Default)]
pub struct Findings {
    pub problems: Vec<String>,
    pub notes: Vec<String>,
    seen: HashSet<String>,
}

impl Findings {
    fn problem(&mut self, key: String, message: String) {
        if self.seen.insert(key) {
            self.problems.push(message);
        }
    }

    fn note(&mut self, key: String, message: String) {
        if self.seen.insert(key) {
            self.notes.push(message);
        }
    }
}

struct Rules<'a> {
    op_type: &'a str,
    schema: &'a Value,
    registry: Option<Registry<'a>>,
    has_refs: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum RefKind {
    Fits,
    WrongType,
    Missing,
}

struct Ref {
    kind: RefKind,
    path: String,
    targets: Vec<String>,
    points_at: Option<String>,
}

#[derive(Default)]
struct Tally {
    tried: u32,
    accepted: u32,
}

/// Tries every `validate.js` on operations made up from its schema, one
/// after the other, as the app would see them, and reports what no rule
/// should do: refer to nothing or the wrong type and still accept, give two
/// answers for one operation, or run out of steps.
pub fn run(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    seed: u32,
) -> Findings {
    let mut by_topic: BTreeMap<&str, Vec<Rules>> = BTreeMap::new();
    for (topic_type, op_type, schema, _) in defined_op_types(tool) {
        by_topic.entry(topic_type).or_default().push(Rules {
            op_type,
            schema,
            registry: registry(schema),
            has_refs: !refs::find(schema).is_empty(),
        });
    }
    let mut findings = Findings::default();
    for (topic_type, rules) in &by_topic {
        let mut random = ChaCha8Rng::seed_from_u64(u64::from(seed));
        fuzz_topic(
            tool,
            topic_type,
            rules,
            validator,
            sandbox,
            &mut random,
            &mut findings,
        );
    }
    findings
}

fn fuzz_topic(
    tool: &Tool,
    topic_type: &str,
    rules: &[Rules],
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    random: &mut ChaCha8Rng,
    findings: &mut Findings,
) {
    let authors: Vec<String> = (0..3).map(|_| hex(random)).collect();
    let mut accepted = Accepted::default();
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    let rounds = (100 * rules.len()).min(800);
    for round in 0..rounds {
        let op_rules = rules.choose(random).expect(NOT_EMPTY);
        let where_ = format!(
            "operation type {} of topic type {topic_type}",
            op_rules.op_type
        );
        let Some((payload, refs)) = fitting_payload(op_rules, validator, &accepted, random) else {
            continue;
        };
        let tally = tallies.entry(op_rules.op_type).or_default();
        tally.tried += 1;
        let author = authors.choose(random).expect(NOT_EMPTY).clone();
        let op = Op {
            hash: hex(random),
            author,
            timestamp: (round as u64 + 1) * 1000,
            op_type: op_rules.op_type.to_string(),
            payload: payload.clone(),
            deps: Vec::new(),
        };
        let example = describe(&payload, &refs);

        let first = tool.validate_rules(topic_type, &op, sandbox, &accepted);
        let second = tool.validate_rules(topic_type, &op, sandbox, &accepted);
        if first.is_ok() != second.is_ok() {
            findings.problem(
                format!("{where_}/differs"),
                format!("{where_}: validate.js gave two answers for the same operation, such as {example}: every device must reach the same one"),
            );
        }
        match &first {
            Err(RulesRejection::Failed(SandboxError::OutOfSteps | SandboxError::OutOfMemory)) => {
                let what = if matches!(first, Err(RulesRejection::Failed(SandboxError::OutOfSteps)))
                {
                    "steps"
                } else {
                    "memory"
                };
                findings.problem(
                    format!("{where_}/limits"),
                    format!("{where_}: validate.js ran out of {what} on {example}, so the app refuses it. Look for a loop that never ends"),
                );
                continue;
            }
            Err(RulesRejection::Failed(error)) => {
                if refs.iter().all(|r| r.kind == RefKind::Fits) {
                    findings.note(
                        format!("{where_}/threw"),
                        format!("{where_}: validate.js {error} on {example}, which refuses it; if that is meant, return false instead"),
                    );
                }
                continue;
            }
            Err(RulesRejection::NotTrue(verdict)) if !verdict.is_boolean() => {
                findings.note(
                    format!("{where_}/not-boolean"),
                    format!("{where_}: validate.js returned {verdict} for {example}, which refuses it: only exactly true accepts"),
                );
                continue;
            }
            Err(_) => continue,
            Ok(()) => {}
        }
        tally.accepted += 1;
        accepted.push(json!(op));
        report_accepted_refs(&where_, &refs, &example, findings);
    }
    note_unexercised(topic_type, rules, &tallies, findings);
}

fn fitting_payload(
    rules: &Rules,
    validator: &dyn SchemaValidator,
    accepted: &Accepted,
    random: &mut ChaCha8Rng,
) -> Option<(Value, Vec<Ref>)> {
    let registry = rules.registry.as_ref()?;
    let base = referencing::uri::from_str(SCHEMA_URI).expect("a valid URI");
    for _ in 0..8 {
        let mut refs = Vec::new();
        let resolver = registry.resolver(base.clone());
        let payload =
            PayloadGenerator::new(random, rules.schema, resolver, |random, targets, path| {
                let made = pick_ref(random, accepted, targets, path);
                let hash = made.1.clone();
                refs.push(made.0);
                hash
            })
            .payload();
        if validator.check(rules.schema, &payload).is_ok() {
            return Some((payload, refs));
        }
    }
    None
}

/// Mostly an earlier operation of a type the field refers to, sometimes one
/// of another type, sometimes nothing at all.
fn pick_ref(
    random: &mut ChaCha8Rng,
    accepted: &Accepted,
    targets: &[String],
    path: &str,
) -> (Ref, String) {
    let type_of = |op: &Value| op["type"].as_str().unwrap_or_default().to_string();
    let (fitting, other): (Vec<&Value>, Vec<&Value>) = accepted
        .all()
        .iter()
        .partition(|op| targets.contains(&type_of(op)));
    let roll = random.random::<f64>();
    // With nothing of the right type yet, half wrong type and half nothing.
    let wrong_type_below = if fitting.is_empty() { 0.5 } else { 0.875 };
    let (kind, chosen) = if !fitting.is_empty() && roll < 0.75 {
        (
            RefKind::Fits,
            Some(*fitting.choose(random).expect(NOT_EMPTY)),
        )
    } else if !other.is_empty() && roll < wrong_type_below {
        (
            RefKind::WrongType,
            Some(*other.choose(random).expect(NOT_EMPTY)),
        )
    } else {
        (RefKind::Missing, None)
    };
    let hash = chosen.map_or_else(
        || hex(random),
        |op| op["hash"].as_str().unwrap_or_default().to_string(),
    );
    let made = Ref {
        kind,
        path: path.to_string(),
        targets: targets.to_vec(),
        points_at: chosen.map(type_of),
    };
    (made, hash)
}

fn report_accepted_refs(where_: &str, refs: &[Ref], example: &str, findings: &mut Findings) {
    for r in refs {
        let field = field_name(&r.path);
        let shape = generic_path(&r.path);
        match r.kind {
            RefKind::Missing => findings.problem(
                format!("{where_}/missing{shape}"),
                format!("{where_}: validate.js accepted one whose {field} refers to an operation that does not exist or that its author had not seen, such as {example}: refuse it when ctx.get({field}) is null"),
            ),
            RefKind::WrongType => findings.problem(
                format!("{where_}/wrong-type{shape}"),
                format!(
                    "{where_}: validate.js accepted one whose {field} refers to an operation of type {}, but its schema says it refers to {}, such as {example}: check the type of what ctx.get({field}) returns",
                    r.points_at.as_deref().unwrap_or("?"),
                    r.targets.join(" or ")
                ),
            ),
            RefKind::Fits => {}
        }
    }
}

fn note_unexercised(
    topic_type: &str,
    rules: &[Rules],
    tallies: &BTreeMap<&str, Tally>,
    findings: &mut Findings,
) {
    for op_rules in rules {
        let where_ = format!(
            "operation type {} of topic type {topic_type}",
            op_rules.op_type
        );
        let tally = tallies.get(op_rules.op_type);
        match tally {
            None => findings.note(
                format!("{where_}/unfit"),
                format!("{where_}: could not make up a payload that fits its schema.json, so its validate.js was not tried; give the schema \"examples\""),
            ),
            Some(tally) if tally.accepted == 0 => {
                let hint = if op_rules.has_refs {
                    "give its schema.json an \"examples\" entry that does"
                } else {
                    "give its schema.json an \"examples\" entry that does, and if it refers to other operations, mark where with \"refersTo\""
                };
                findings.note(
                    format!("{where_}/never"),
                    format!("{where_}: validate.js refused all {} made-up operations that fit its schema; if some should pass, {hint}", tally.tried),
                );
            }
            Some(_) => {}
        }
    }
}

fn field_name(path: &str) -> String {
    if path == "/" {
        "payload".to_string()
    } else {
        format!("payload{}", path.replace('/', "."))
    }
}

/// One finding per field, whichever item of a list it was.
fn generic_path(path: &str) -> String {
    path.split('/')
        .map(|part| {
            if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
                "*"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The payload in a line, with hashes cut short and what each reference
/// points at.
fn describe(payload: &Value, refs: &[Ref]) -> String {
    let mut text = with_short_hashes(payload).to_string();
    if text.chars().count() > MAX_EXAMPLE_CHARS {
        text = format!(
            "{}…",
            text.chars().take(MAX_EXAMPLE_CHARS).collect::<String>()
        );
    }
    let pointing: Vec<String> = refs
        .iter()
        .map(|r| {
            let field = r.path.trim_start_matches('/').replace('/', ".");
            let field = if field.is_empty() {
                "payload".to_string()
            } else {
                field
            };
            format!("{field} → {}", r.points_at.as_deref().unwrap_or("nothing"))
        })
        .collect();
    if pointing.is_empty() {
        text
    } else {
        format!("{text} ({})", pointing.join(", "))
    }
}

// On the value, not its JSON text, so quotes inside strings cannot throw it off.
fn with_short_hashes(value: &Value) -> Value {
    match value {
        Value::String(text) if text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit()) => {
            Value::String(format!("{}…", &text[..8]))
        }
        Value::Array(items) => Value::Array(items.iter().map(with_short_hashes).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, child)| (key.clone(), with_short_hashes(child)))
                .collect(),
        ),
        other => other.clone(),
    }
}

// ChaCha gives the same numbers for a seed in every version, so the app and
// the server make up the same operations and agree on a tool.
fn hex(rng: &mut ChaCha8Rng) -> String {
    (0..32)
        .map(|_| format!("{:02x}", rng.random::<u8>()))
        .collect()
}

fn registry(schema: &Value) -> Option<Registry<'_>> {
    Registry::new()
        .draft(Draft::Draft202012)
        .add(SCHEMA_URI, schema)
        .ok()?
        .prepare()
        .ok()
}
