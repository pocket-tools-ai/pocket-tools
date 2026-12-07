use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rand::{RngExt, SeedableRng, seq::IndexedRandom};
use rand_chacha::ChaCha8Rng;
use serde_json::{Value, json};
use tool::{Op, OpRules, Playground, RulesRejection, SandboxError, Schema, Tool, ValidationError};

const MAX_EXAMPLE_CHARS: usize = 200;
const NOT_EMPTY: &str = "picks only from lists that have something";
// How often a round first looks for references in its payload. Each look
// costs one more run of validate.js.
const LOOK_FOR_REFERENCES: f64 = 0.25;
// Every check together, across topic types: each round runs validate.js at
// most three times, so a tool, however many rules it has, cannot keep a
// server or phone checking for long. Counted, not timed, so the verdict is
// the same on any machine.
const MAX_ROUNDS: usize = 800;
const ROUNDS_PER_OP_TYPE: usize = 100;

/// One thing the fuzzer found, for an agent to act on by `kind` and `at`, and
/// for a person to read in `message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: Kind,
    /// The folder of the operation type, such as `topics/polls/ops/vote`.
    pub at: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    TwoAnswers,
    RanOutOfSteps,
    RanOutOfMemory,
    Threw,
    NotBoolean,
    AcceptsMissingReference,
    AcceptsSeveralTypes,
    NoPayloadFits,
    NeverAccepted,
}

impl Finding {
    fn new(kind: Kind, at: &str, message: String) -> Self {
        Finding {
            kind,
            at: at.to_string(),
            message,
        }
    }
}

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
    too_long_keyword: Option<&'static str>,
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
            too_long_keyword: too_long(schema.json()),
        });
    }
    let mut findings = Findings::default();
    let mut rounds_left = MAX_ROUNDS;
    for (topic_type, rules) in &by_topic {
        let rounds = (ROUNDS_PER_OP_TYPE * rules.len()).min(rounds_left);
        rounds_left -= rounds;
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
        fuzz_topic(tool, topic_type, rules, rounds, &mut rng, &mut findings);
    }
    findings
}

fn fuzz_topic(
    tool: &Tool,
    topic_type: &str,
    rules: &[Rules],
    rounds: usize,
    rng: &mut ChaCha8Rng,
    findings: &mut Findings,
) {
    let authors: Vec<String> = (0..3).map(|_| hex(rng)).collect();
    let mut topic = Playground::new(tool, topic_type);
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    // By operation type: the generic path of each field validate.js looked
    // up, and the types of the operations it accepted it pointing at.
    let mut references: HashMap<&str, BTreeMap<String, BTreeSet<String>>> = HashMap::new();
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
            let found = looked_up(&topic, op_rules.schema, &payload, rng, |payload| {
                op(String::new(), payload)
            });
            for path in found {
                known.entry(path).or_default();
            }
        }
        let mut refs = Vec::new();
        let payload = with_references(payload, "", known, &topic, rng, &mut refs);
        // A hash may break what the schema says of its field.
        if op_rules.schema.check(&payload).is_err() {
            continue;
        }
        let tally = tallies.entry(op_rules.op_type).or_default();
        tally.tried += 1;
        let op = op(hex(rng), payload.clone());
        let example = describe(&payload, &refs);

        let first = topic.validate(&op);
        let second = topic.validate(&op);
        if first.is_ok() != second.is_ok() {
            findings.problem(
                format!("{where_}/differs"),
                Finding::new(
                    Kind::TwoAnswers,
                    &op_rules.folder,
                    format!("{where_}: validate.js gave two answers for the same operation, such as {example}: every device must reach the same one"),
                ),
            );
        }
        match &first {
            Err(ValidationError::Rules(RulesRejection::Failed(
                error @ (SandboxError::OutOfSteps | SandboxError::OutOfMemory),
            ))) => {
                let (kind, what) = if *error == SandboxError::OutOfSteps {
                    (Kind::RanOutOfSteps, "steps")
                } else {
                    (Kind::RanOutOfMemory, "memory")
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
            Err(ValidationError::Rules(RulesRejection::Failed(error))) => {
                if refs.iter().all(|r| r.points_at.is_some()) {
                    findings.note(
                        format!("{where_}/threw"),
                        Finding::new(
                            Kind::Threw,
                            &op_rules.folder,
                            format!("{where_}: validate.js {error} on {example}, which refuses it; if that is meant, return false instead"),
                        ),
                    );
                }
                continue;
            }
            Err(ValidationError::Rules(RulesRejection::NotTrue(verdict)))
                if !verdict.is_boolean() =>
            {
                findings.note(
                    format!("{where_}/not-boolean"),
                    Finding::new(
                        Kind::NotBoolean,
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
        topic.keep(op);
        for r in &refs {
            let field = field_name(&r.path);
            let shape = generic_path(&r.path);
            match &r.points_at {
                None => findings.problem(
                    format!("{where_}/missing{shape}"),
                    Finding::new(
                        Kind::AcceptsMissingReference,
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
    if rules.too_long_keyword.is_some() {
        return None;
    }
    for _ in 0..8 {
        // An error is the schema itself: one that requires itself forever, or
        // bounds no value fits. Trying again would not change it.
        let payload = noson::generate(rules.schema.json(), rng).ok()?;
        if rules.schema.check(&payload).is_ok() {
            return Some(payload);
        }
    }
    None
}

// noson builds whatever length a schema asks for, so one schema asking for a
// billion items would take the memory of whoever checks it. Looked for
// anywhere, even inside annotations: a false alarm only skips made-up
// payloads for that operation type.
const MAX_LENGTH: f64 = 1_000.0;

fn too_long(value: &Value) -> Option<&'static str> {
    match value {
        Value::Object(map) => ["minLength", "minItems", "minContains", "minProperties"]
            .into_iter()
            .find(|keyword| {
                map.get(*keyword)
                    .and_then(Value::as_f64)
                    .is_some_and(|wanted| wanted > MAX_LENGTH)
            })
            .or_else(|| map.values().find_map(too_long)),
        Value::Array(items) => items.iter().find_map(too_long),
        _ => None,
    }
}

/// The generic paths of the payload's string fields that validate.js looks
/// up: each string is swapped for a hash of its own, so a hash asked for
/// tells which field it came from.
fn looked_up(
    topic: &Playground,
    schema: &Schema,
    payload: &Value,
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
    let (_, asked) = topic.validate_watching(&op(tagged));
    asked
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
    topic: &Playground,
    rng: &mut ChaCha8Rng,
    refs: &mut Vec<Ref>,
) -> Value {
    match value {
        Value::String(_) if known.contains_key(&generic_path(at)) => {
            let (hash, points_at) = pick_ref(topic, rng);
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
                    with_references(item, &format!("{at}/{index}"), known, topic, rng, refs)
                })
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, child)| {
                    let here = format!("{at}/{}", escape(&key));
                    let child = with_references(child, &here, known, topic, rng, refs);
                    (key, child)
                })
                .collect(),
        ),
        other => other,
    }
}

/// Mostly an earlier operation, of whatever type, sometimes nothing at all.
fn pick_ref(topic: &Playground, rng: &mut ChaCha8Rng) -> (String, Option<String>) {
    let earlier = topic.ops();
    if earlier.is_empty() || rng.random_bool(0.25) {
        return (hex(rng), None);
    }
    let op = earlier.choose(rng).expect(NOT_EMPTY);
    (op.hash.clone(), Some(op.op_type.clone()))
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
                    Kind::AcceptsSeveralTypes,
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
            None => {
                let why = match op_rules.too_long_keyword {
                    Some(keyword) => format!("its schema.json has a {keyword} above {MAX_LENGTH}"),
                    None => "no payload made up from its schema.json fit it".to_string(),
                };
                findings.note(
                    format!("{where_}/unfit"),
                    Finding::new(
                        Kind::NoPayloadFits,
                        &op_rules.folder,
                        format!("{where_}: {why}, so its validate.js was not tried; say in scenarios.json what it should accept"),
                    ),
                );
            }
            Some(tally) if tally.accepted == 0 => findings.note(
                format!("{where_}/never"),
                Finding::new(
                    Kind::NeverAccepted,
                    &op_rules.folder,
                    format!("{where_}: validate.js refused all {} made-up operations that fit its schema; if some should pass, say which in scenarios.json", tally.tried),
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

/// Each operation type whose schema and validate the tool wrote itself, as
/// (topic type, operation type, schema).
fn defined_op_types(tool: &Tool) -> Vec<(&str, &str, &Schema)> {
    let mut found = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
        for (op_type, declared) in &topic.op_types {
            if let OpRules::DefinedByTool { schema, .. } = &declared.rules {
                found.push((topic_type.as_str(), op_type.as_str(), schema));
            }
        }
    }
    found
}
