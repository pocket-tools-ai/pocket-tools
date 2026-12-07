use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
};

use rand::{RngExt, SeedableRng, seq::IndexedRandom};
use rand_chacha::ChaCha8Rng;
use referencing::{Draft, Registry};
use serde_json::{Value, json};
use tool::{Op, RulesRejection, SandboxError, Schema, Tool, TopicContext};

mod generate;

use generate::PayloadGenerator;

use crate::{
    accepted::Accepted,
    checks::{Finding, FindingKind, defined_op_types},
};

const MAX_EXAMPLE_CHARS: usize = 200;
const NOT_EMPTY: &str = "picks only from lists that have something";
// Only names the schema while its $refs are looked up.
const SCHEMA_URI: &str = "urn:einesdebutxaca:schema";
// How often a round first looks for references in its payload. Each look
// costs one more run of validate.js.
const LOOK_FOR_REFERENCES: f64 = 0.25;

#[derive(Default)]
pub struct Findings {
    pub problems: Vec<Finding>,
    pub notes: Vec<Finding>,
    seen: HashSet<String>,
}

impl Findings {
    fn problem(&mut self, key: String, finding: Finding) {
        if self.seen.insert(key) {
            self.problems.push(finding);
        }
    }

    fn note(&mut self, key: String, finding: Finding) {
        if self.seen.insert(key) {
            self.notes.push(finding);
        }
    }
}

struct Rules<'a> {
    op_type: &'a str,
    folder: String,
    schema: &'a Schema,
    registry: Option<Registry<'a>>,
}

/// A payload field that holds another operation's hash.
struct Ref {
    path: String,
    /// The type of the earlier operation it points at; None when it points
    /// at nothing.
    points_at: Option<String>,
}

#[derive(Default)]
struct Tally {
    tried: u32,
    accepted: u32,
}

/// Tries every `validate.js` on operations made up from its schema, one
/// after the other, as the app would see them, and reports what no rule
/// should do: accept a reference to nothing, give two answers for one
/// operation, or run out of steps.
///
/// Nothing in the schema says which fields refer to other operations: the
/// checks watch which payload values `validate.js` looks up with `ctx.get`,
/// then try those fields with hashes of earlier operations and of nothing.
pub fn run(tool: &Tool, seed: u32) -> Findings {
    let mut by_topic: BTreeMap<&str, Vec<Rules>> = BTreeMap::new();
    for (topic_type, op_type, schema) in defined_op_types(tool) {
        by_topic.entry(topic_type).or_default().push(Rules {
            op_type,
            folder: format!("topics/{topic_type}/ops/{op_type}"),
            schema,
            registry: registry(schema.json()),
        });
    }
    let mut findings = Findings::default();
    for (topic_type, rules) in &by_topic {
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
        fuzz_topic(tool, topic_type, rules, &mut rng, &mut findings);
    }
    findings
}

fn fuzz_topic(
    tool: &Tool,
    topic_type: &str,
    rules: &[Rules],
    rng: &mut ChaCha8Rng,
    findings: &mut Findings,
) {
    let authors: Vec<String> = (0..3).map(|_| hex(rng)).collect();
    let mut accepted = Accepted::default();
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    // By operation type: the generic path of each field validate.js looked
    // up, and the types of the operations it accepted it pointing at.
    let mut references: HashMap<&str, BTreeMap<String, BTreeSet<String>>> = HashMap::new();
    let rounds = (100 * rules.len()).min(800);
    for round in 0..rounds {
        let op_rules = rules.choose(rng).expect(NOT_EMPTY);
        let where_ = format!(
            "operation type {} of topic type {topic_type}",
            op_rules.op_type
        );
        let Some(payload) = fitting_payload(op_rules, rng) else {
            continue;
        };
        let author = authors.choose(rng).expect(NOT_EMPTY).clone();
        let op = |hash: String, payload: Value| Op {
            hash,
            author: author.clone(),
            timestamp: (round as u64 + 1) * 1000,
            op_type: op_rules.op_type.to_string(),
            payload,
            deps: Vec::new(),
        };
        let known = references.entry(op_rules.op_type).or_default();
        if rng.random_bool(LOOK_FOR_REFERENCES) {
            let found = looked_up(
                tool,
                topic_type,
                op_rules.schema,
                &payload,
                &accepted,
                rng,
                |payload| op(String::new(), payload),
            );
            for path in found {
                known.entry(path).or_default();
            }
        }
        let mut refs = Vec::new();
        let payload = with_references(payload, "", known, &accepted, rng, &mut refs);
        // A hash may break what the schema says of its field.
        if op_rules.schema.check(&payload).is_err() {
            continue;
        }
        let tally = tallies.entry(op_rules.op_type).or_default();
        tally.tried += 1;
        let op = op(hex(rng), payload.clone());
        let example = describe(&payload, &refs);

        let first = tool.validate_rules(topic_type, &op, &accepted);
        let second = tool.validate_rules(topic_type, &op, &accepted);
        if first.is_ok() != second.is_ok() {
            findings.problem(
                format!("{where_}/differs"),
                Finding::new(
                    FindingKind::TwoAnswers,
                    &op_rules.folder,
                    format!("{where_}: validate.js gave two answers for the same operation, such as {example}: every device must reach the same one"),
                ),
            );
        }
        match &first {
            Err(RulesRejection::Failed(
                error @ (SandboxError::OutOfSteps | SandboxError::OutOfMemory),
            )) => {
                let (kind, what) = if *error == SandboxError::OutOfSteps {
                    (FindingKind::RanOutOfSteps, "steps")
                } else {
                    (FindingKind::RanOutOfMemory, "memory")
                };
                findings.problem(
                    format!("{where_}/limits"),
                    Finding::new(
                        kind,
                        &op_rules.folder,
                        format!("{where_}: validate.js ran out of {what} on {example}, so the app refuses it. Look for a loop that never ends"),
                    ),
                );
                continue;
            }
            Err(RulesRejection::Failed(error)) => {
                if refs.iter().all(|r| r.points_at.is_some()) {
                    findings.note(
                        format!("{where_}/threw"),
                        Finding::new(
                            FindingKind::Threw,
                            &op_rules.folder,
                            format!("{where_}: validate.js {error} on {example}, which refuses it; if that is meant, return false instead"),
                        ),
                    );
                }
                continue;
            }
            Err(RulesRejection::NotTrue(verdict)) if !verdict.is_boolean() => {
                findings.note(
                    format!("{where_}/not-boolean"),
                    Finding::new(
                        FindingKind::NotBoolean,
                        &op_rules.folder,
                        format!("{where_}: validate.js returned {verdict} for {example}, which refuses it: only exactly true accepts"),
                    ),
                );
                continue;
            }
            Err(_) => continue,
            Ok(()) => {}
        }
        tally.accepted += 1;
        accepted.push(json!(op));
        for r in &refs {
            let field = field_name(&r.path);
            let shape = generic_path(&r.path);
            match &r.points_at {
                None => findings.problem(
                    format!("{where_}/missing{shape}"),
                    Finding::new(
                        FindingKind::AcceptsMissingReference,
                        &op_rules.folder,
                        format!("{where_}: validate.js accepted one whose {field} refers to an operation that does not exist or that its author had not seen, such as {example}: refuse it when ctx.get({field}) is null"),
                    ),
                ),
                Some(op_type) => {
                    known.entry(shape).or_default().insert(op_type.clone());
                }
            }
        }
    }
    note_several_types(topic_type, rules, &references, findings);
    note_unexercised(topic_type, rules, &tallies, findings);
}

fn fitting_payload(rules: &Rules, rng: &mut ChaCha8Rng) -> Option<Value> {
    let registry = rules.registry.as_ref()?;
    let base = referencing::uri::from_str(SCHEMA_URI).expect("a valid URI");
    for _ in 0..8 {
        let resolver = registry.resolver(base.clone());
        let payload = PayloadGenerator::new(rng, rules.schema.json(), resolver).payload();
        if rules.schema.check(&payload).is_ok() {
            return Some(payload);
        }
    }
    None
}

/// Answers like the operations accepted so far, and remembers every hash it
/// was asked for.
struct Watching<'a> {
    accepted: &'a Accepted,
    asked: RefCell<Vec<String>>,
}

impl TopicContext for Watching<'_> {
    fn get(&self, hash: &str) -> Option<Value> {
        self.asked.borrow_mut().push(hash.to_string());
        self.accepted.get(hash)
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        self.asked.borrow_mut().push(hash.to_string());
        self.accepted.get_log(hash, max_ops)
    }
}

/// The generic paths of the payload's string fields that validate.js looks
/// up: each string is swapped for a hash of its own, so a hash asked for
/// tells which field it came from.
fn looked_up(
    tool: &Tool,
    topic_type: &str,
    schema: &Schema,
    payload: &Value,
    accepted: &Accepted,
    rng: &mut ChaCha8Rng,
    op: impl Fn(Value) -> Op,
) -> Vec<String> {
    let mut paths_by_hash = HashMap::new();
    let mut tagged = payload.clone();
    for path in string_paths(payload, "") {
        let hash = hex(rng);
        let mut with_hash = tagged.clone();
        *with_hash
            .pointer_mut(&path)
            .expect("a path read from the payload") = json!(hash);
        // Only where a hash still fits the schema.
        if schema.check(&with_hash).is_ok() {
            tagged = with_hash;
            paths_by_hash.insert(hash, path);
        }
    }
    let watching = Watching {
        accepted,
        asked: RefCell::default(),
    };
    tool.validate_rules(topic_type, &op(tagged), &watching).ok();
    watching
        .asked
        .into_inner()
        .iter()
        .filter_map(|hash| paths_by_hash.get(hash))
        .map(|path| generic_path(path))
        .collect()
}

fn string_paths(value: &Value, at: &str) -> Vec<String> {
    match value {
        Value::String(_) => vec![at.to_string()],
        Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| string_paths(item, &format!("{at}/{index}")))
            .collect(),
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, child)| string_paths(child, &format!("{at}/{}", escape(key))))
            .collect(),
        _ => Vec::new(),
    }
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The payload with every field known to hold a reference pointing at an
/// earlier operation of any type, or at nothing.
fn with_references(
    value: Value,
    at: &str,
    known: &BTreeMap<String, BTreeSet<String>>,
    accepted: &Accepted,
    rng: &mut ChaCha8Rng,
    refs: &mut Vec<Ref>,
) -> Value {
    match value {
        Value::String(_) if known.contains_key(&generic_path(at)) => {
            let (hash, points_at) = pick_ref(accepted, rng);
            refs.push(Ref {
                path: at.to_string(),
                points_at,
            });
            Value::String(hash)
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(index, item)| {
                    with_references(item, &format!("{at}/{index}"), known, accepted, rng, refs)
                })
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, child)| {
                    let here = format!("{at}/{}", escape(&key));
                    let child = with_references(child, &here, known, accepted, rng, refs);
                    (key, child)
                })
                .collect(),
        ),
        other => other,
    }
}

/// Mostly an earlier operation, of whatever type, sometimes nothing at all.
fn pick_ref(accepted: &Accepted, rng: &mut ChaCha8Rng) -> (String, Option<String>) {
    let earlier = accepted.all();
    if earlier.is_empty() || rng.random_bool(0.25) {
        return (hex(rng), None);
    }
    let op = earlier.choose(rng).expect(NOT_EMPTY);
    (
        op["hash"].as_str().unwrap_or_default().to_string(),
        Some(op["type"].as_str().unwrap_or_default().to_string()),
    )
}

/// A field accepted pointing at operations of several types may only mean
/// one, and validate.js forgot to check which.
fn note_several_types(
    topic_type: &str,
    rules: &[Rules],
    references: &HashMap<&str, BTreeMap<String, BTreeSet<String>>>,
    findings: &mut Findings,
) {
    for op_rules in rules {
        let Some(fields) = references.get(op_rules.op_type) else {
            continue;
        };
        for (shape, types) in fields {
            if types.len() < 2 {
                continue;
            }
            let where_ = format!(
                "operation type {} of topic type {topic_type}",
                op_rules.op_type
            );
            let field = field_name(shape);
            let types = types.iter().cloned().collect::<Vec<_>>().join(", ");
            findings.note(
                format!("{where_}/several-types{shape}"),
                Finding::new(
                    FindingKind::AcceptsSeveralTypes,
                    &op_rules.folder,
                    format!("{where_}: validate.js accepted {field} pointing at operations of types {types}; if it means only one, check the type of what ctx.get({field}) returns"),
                ),
            );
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
        match tallies.get(op_rules.op_type) {
            None => findings.note(
                format!("{where_}/unfit"),
                Finding::new(
                    FindingKind::NoPayloadFits,
                    &op_rules.folder,
                    format!("{where_}: could not make up a payload that fits its schema.json, so its validate.js was not tried; give the schema \"examples\""),
                ),
            ),
            Some(tally) if tally.accepted == 0 => findings.note(
                format!("{where_}/never"),
                Finding::new(
                    FindingKind::NeverAccepted,
                    &op_rules.folder,
                    format!("{where_}: validate.js refused all {} made-up operations that fit its schema; if some should pass, give its schema.json an \"examples\" entry that does", tally.tried),
                ),
            ),
            Some(_) => {}
        }
    }
}

fn field_name(path: &str) -> String {
    if path.is_empty() || path == "/" {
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
