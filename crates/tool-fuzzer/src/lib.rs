pub mod report;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rand::{RngExt, SeedableRng, seq::IndexedRandom};
use rand_chacha::ChaCha8Rng;
use serde::Serialize;
use serde_json::{Value, json};
use tool::{
    Author, InMemoryTopic, MissingOp, OpHash, RulesRejection, SandboxError, Schema, Tool, WrittenOp,
};

const MAX_EXAMPLE_CHARS: usize = 200;
const NOT_EMPTY: &str = "picks only from lists that have something";
// Each look runs validate.js again.
const LOOK_FOR_REFERENCES: f64 = 0.25;
// For the whole tool, so that none keeps a server checking for long. Counted,
// not timed, so the verdict is the same on any machine.
const MAX_ROUNDS: usize = 800;
const ROUNDS_PER_OP_TYPE: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: String,
    pub at: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    TwoAnswers,
    RanOutOfSteps,
    RanOutOfMemory,
    Threw,
    NotBoolean,
    AcceptsSeveralTypes,
    NoPayloadFits,
    NeverAccepted,
}

impl Finding {
    pub fn new(kind: impl Serialize, at: impl Into<String>, message: impl Into<String>) -> Self {
        Finding {
            kind: kind_name(&kind),
            at: at.into(),
            message: message.into(),
        }
    }
}

fn kind_name(kind: &impl Serialize) -> String {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => name,
        Ok(Value::Object(fields)) => fields
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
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

struct OpTypeToFuzz<'a> {
    op_type: &'a str,
    folder: String,
    schema: &'a Schema,
    too_large: bool,
}

struct ReferenceField {
    path: String,
    /// The type of the earlier operation it points at.
    referenced_op_type: String,
}

#[derive(Default)]
struct Tally {
    tried: u32,
    accepted: u32,
}

/// No schema says which fields refer to other operations: those `validate.js`
/// looks up are tried with hashes of earlier ones.
pub fn fuzz_rules(tool: &Tool, seed: u32) -> Findings {
    let mut by_topic: BTreeMap<&str, Vec<OpTypeToFuzz>> = BTreeMap::new();
    for (topic_type, topic) in &tool.topic_types {
        for (op_type, declared) in &topic.op_types {
            by_topic
                .entry(topic_type.as_str())
                .or_default()
                .push(OpTypeToFuzz {
                    op_type: op_type.as_str(),
                    folder: declared.folder.clone(),
                    schema: &declared.schema,
                    too_large: too_large(declared.schema.json()),
                });
        }
    }
    let mut findings = Findings::default();
    // Shared evenly, so no operation type goes untried for coming last.
    let op_types: usize = by_topic.values().map(Vec::len).sum();
    let rounds_per_op_type = ROUNDS_PER_OP_TYPE.min(MAX_ROUNDS / op_types.max(1));
    for (topic_type, rules) in &by_topic {
        let rounds = rounds_per_op_type * rules.len();
        // ChaCha gives the same numbers for a seed in every version: the app and
        // the server must agree on a tool.
        let mut rng = ChaCha8Rng::seed_from_u64(u64::from(seed));
        fuzz_topic(tool, topic_type, rules, rounds, &mut rng, &mut findings);
    }
    findings
}

fn fuzz_topic(
    tool: &Tool,
    topic_type: &str,
    rules: &[OpTypeToFuzz],
    rounds: usize,
    rng: &mut ChaCha8Rng,
    findings: &mut Findings,
) {
    let authors: Vec<Author> = (0..3).map(|_| Author::from(random_bytes(rng))).collect();
    let mut topic = InMemoryTopic::new(tool, topic_type);
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    // By operation type, then field: the types of the operations it was accepted
    // pointing at.
    let mut references: HashMap<&str, BTreeMap<String, BTreeSet<String>>> = HashMap::new();
    for _ in 0..rounds {
        let op_rules = rules.choose(rng).expect(NOT_EMPTY);
        let op_type_description = format!(
            "operation type {} of topic type {topic_type}",
            op_rules.op_type
        );
        let Some(payload) = fitting_payload(op_rules, rng) else {
            continue;
        };
        let author = *authors.choose(rng).expect(NOT_EMPTY);
        let op = |payload: Value| WrittenOp {
            author,
            op_type: op_rules.op_type.to_string(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        };
        let known = references.entry(op_rules.op_type).or_default();
        if rng.random_bool(LOOK_FOR_REFERENCES) {
            let found = find_reference_fields(&topic, op_rules.schema, &payload, rng, op);
            for path in found {
                known.entry(path).or_default();
            }
        }
        let mut refs = Vec::new();
        let payload = with_references(payload, "", known, &topic, rng, &mut refs);
        // A hash may not fit the field's schema.
        if op_rules.schema.check(&payload).is_err() {
            continue;
        }
        let tally = tallies.entry(op_rules.op_type).or_default();
        tally.tried += 1;
        let hash = OpHash::from(random_bytes(rng));
        let op = op(payload.clone());
        let example = describe(&payload, &refs);

        let first = topic.validate(&op);
        let second = topic.validate(&op);
        if accepted(&first) != accepted(&second) {
            findings.problem(
                format!("{op_type_description}/differs"),
                Finding::new(
                    FindingKind::TwoAnswers,
                    &op_rules.folder,
                    format!("{op_type_description}: validate.js gave two answers for the same operation, such as {example}: every device must reach the same one"),
                ),
            );
        }
        match &first {
            Ok(Err(RulesRejection::Failed(
                error @ (SandboxError::OutOfSteps | SandboxError::OutOfMemory),
            ))) => {
                let (kind, what) = if *error == SandboxError::OutOfSteps {
                    (FindingKind::RanOutOfSteps, "steps")
                } else {
                    (FindingKind::RanOutOfMemory, "memory")
                };
                findings.problem(
                    format!("{op_type_description}/limits"),
                    Finding::new(
                        kind,
                        &op_rules.folder,
                        format!("{op_type_description}: validate.js ran out of {what} on {example}, so the app refuses it. Look for a loop that never ends"),
                    ),
                );
                continue;
            }
            Ok(Err(RulesRejection::Failed(error))) => {
                findings.note(
                    format!("{op_type_description}/threw"),
                    Finding::new(
                        FindingKind::Threw,
                        &op_rules.folder,
                        format!("{op_type_description}: validate.js {error} on {example}, which refuses it; if that is meant, return false instead"),
                    ),
                );
                continue;
            }
            Ok(Err(RulesRejection::NotTrue(verdict))) if !verdict.is_boolean() => {
                findings.note(
                    format!("{op_type_description}/not-boolean"),
                    Finding::new(
                        FindingKind::NotBoolean,
                        &op_rules.folder,
                        format!("{op_type_description}: validate.js returned {verdict} for {example}, which refuses it: only exactly true accepts"),
                    ),
                );
                continue;
            }
            Ok(Err(_)) | Err(_) => continue,
            Ok(Ok(())) => {}
        }
        tally.accepted += 1;
        topic.add_accepted_op(hash, op);
        for r in &refs {
            known
                .entry(generic_path(&r.path))
                .or_default()
                .insert(r.referenced_op_type.clone());
        }
    }
    note_several_types(topic_type, rules, &references, findings);
    note_unexercised(topic_type, rules, &tallies, findings);
}

pub fn example_of(schema: &Schema) -> Option<Value> {
    let examples = schema.json()["examples"].as_array().into_iter().flatten();
    let mut fitting = examples.filter(|example| schema.check(example).is_ok());
    if let Some(example) = fitting.next() {
        return Some(example.clone());
    }
    if too_large(schema.json()) {
        return None;
    }
    fitting_value(schema, &mut ChaCha8Rng::seed_from_u64(0))
}

fn fitting_payload(rules: &OpTypeToFuzz, rng: &mut ChaCha8Rng) -> Option<Value> {
    if rules.too_large {
        return None;
    }
    fitting_value(rules.schema, rng)
}

fn fitting_value(schema: &Schema, rng: &mut ChaCha8Rng) -> Option<Value> {
    for _ in 0..8 {
        // An error is the schema's own: trying again would not change it.
        let value = noson::generate(schema.json(), rng).ok()?;
        if schema.check(&value).is_ok() {
            return Some(value);
        }
    }
    None
}

// noson builds whatever a schema allows, which could take all the memory. This
// overestimates what it could build, with noson's defaults for unset bounds.
const MAX_PAYLOAD_SIZE: f64 = 100_000.0;
const NOSON_MAX_DEPTH: u32 = 16;
const NOSON_STRING_LENGTH: f64 = 10.0;
const NOSON_ITEMS: f64 = 3.0;

fn too_large(schema: &Value) -> bool {
    largest_payload(schema, schema, 0) > MAX_PAYLOAD_SIZE
}

/// In characters and values.
fn largest_payload(root: &Value, schema: &Value, depth: u32) -> f64 {
    let Value::Object(map) = schema else {
        return 1.0;
    };
    // Here a $ref and what it leads to are a level each, so this goes twice as
    // deep as noson.
    if depth > 2 * NOSON_MAX_DEPTH {
        return 1.0;
    }
    let number = |keyword: &str| map.get(keyword).and_then(Value::as_f64);
    let inner = |subschema: &Value| largest_payload(root, subschema, depth + 1);
    let subschemas = |keyword: &str| -> f64 {
        match map.get(keyword) {
            Some(Value::Array(list)) => list.iter().map(inner).sum(),
            Some(one) => inner(one),
            None => 0.0,
        }
    };
    let named_subschemas = |keyword: &str| -> f64 {
        match map.get(keyword) {
            Some(Value::Object(by_name)) => by_name.values().map(inner).sum(),
            _ => 0.0,
        }
    };

    let mut size = 1.0;
    if let Some(target) = map
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|pointer| pointer.strip_prefix('#'))
        .and_then(|pointer| root.pointer(pointer))
    {
        size += inner(target);
    }
    let min_length = number("minLength").unwrap_or(0.0);
    size += number("maxLength").unwrap_or(min_length.max(NOSON_STRING_LENGTH));

    let min_items = ["minItems", "minContains"]
        .into_iter()
        .filter_map(number)
        .fold(0.0, f64::max);
    let items = number("maxItems").unwrap_or(min_items.max(NOSON_ITEMS));
    let largest_item = ["items", "contains", "additionalProperties"]
        .into_iter()
        .map(subschemas)
        .fold(1.0, f64::max);
    size += items * largest_item + subschemas("prefixItems");

    let min_properties = number("minProperties").unwrap_or(0.0);
    size += number("maxProperties").unwrap_or(min_properties) * largest_item;
    size += named_subschemas("properties") + named_subschemas("patternProperties");
    for keyword in ["allOf", "anyOf", "oneOf", "then", "else"] {
        size += subschemas(keyword);
    }
    size
}

/// Each string is swapped for a hash of its own, which tells its field when the
/// rules ask for it.
fn find_reference_fields(
    topic: &InMemoryTopic,
    schema: &Schema,
    payload: &Value,
    rng: &mut ChaCha8Rng,
    op: impl Fn(Value) -> WrittenOp,
) -> Vec<String> {
    let mut paths_by_hash = HashMap::new();
    let mut tagged = payload.clone();
    for path in string_paths(payload, "") {
        let hash = OpHash::from(random_bytes(rng));
        let mut with_hash = tagged.clone();
        *with_hash
            .pointer_mut(&path)
            .expect("a path read from the payload") = json!(hash);
        if schema.check(&with_hash).is_ok() {
            tagged = with_hash;
            paths_by_hash.insert(hash, path);
        }
    }
    // The rules stop at the first of these hashes, which names nothing: an
    // earlier operation's in its place lets them ask for the next.
    let mut found = Vec::new();
    while let Some(path) = topic
        .hashes_looked_up_by_rules(&op(tagged.clone()))
        .iter()
        .find_map(|hash| paths_by_hash.remove(hash))
    {
        found.push(generic_path(&path));
        let Some((earlier, _)) = pick_earlier_operation(topic, rng) else {
            break;
        };
        *tagged
            .pointer_mut(&path)
            .expect("a path read from the payload") = json!(earlier);
    }
    found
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

fn with_references(
    value: Value,
    at: &str,
    known: &BTreeMap<String, BTreeSet<String>>,
    topic: &InMemoryTopic,
    rng: &mut ChaCha8Rng,
    refs: &mut Vec<ReferenceField>,
) -> Value {
    match value {
        Value::String(text) if known.contains_key(&generic_path(at)) => {
            let Some((hash, referenced_op_type)) = pick_earlier_operation(topic, rng) else {
                return Value::String(text);
            };
            refs.push(ReferenceField {
                path: at.to_string(),
                referenced_op_type,
            });
            json!(hash)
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

fn pick_earlier_operation(topic: &InMemoryTopic, rng: &mut ChaCha8Rng) -> Option<(OpHash, String)> {
    let (hash, op) = topic.ops().choose(rng)?;
    Some((*hash, op.op_type.clone()))
}

fn note_several_types(
    topic_type: &str,
    rules: &[OpTypeToFuzz],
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
            let op_type_description = format!(
                "operation type {} of topic type {topic_type}",
                op_rules.op_type
            );
            let field = field_name(shape);
            let types = types.iter().cloned().collect::<Vec<_>>().join(", ");
            findings.note(
                format!("{op_type_description}/several-types{shape}"),
                Finding::new(
                    FindingKind::AcceptsSeveralTypes,
                    &op_rules.folder,
                    format!("{op_type_description}: validate.js accepted {field} pointing at operations of types {types}; if it means only one, check the type of what ctx.get({field}) returns"),
                ),
            );
        }
    }
}

fn note_unexercised(
    topic_type: &str,
    rules: &[OpTypeToFuzz],
    tallies: &BTreeMap<&str, Tally>,
    findings: &mut Findings,
) {
    for op_rules in rules {
        let op_type_description = format!(
            "operation type {} of topic type {topic_type}",
            op_rules.op_type
        );
        match tallies.get(op_rules.op_type) {
            None => {
                let why = if op_rules.too_large {
                    "its schema.json allows payloads too large to make up (bound its maxLength and maxItems)"
                } else {
                    "no payload made up from its schema.json fit it"
                };
                findings.note(
                    format!("{op_type_description}/unfit"),
                    Finding::new(
                        FindingKind::NoPayloadFits,
                        &op_rules.folder,
                        format!("{op_type_description}: {why}, so its validate.js was not tried; say in scenarios.json what it should accept"),
                    ),
                );
            }
            Some(tally) if tally.accepted == 0 => findings.note(
                format!("{op_type_description}/never"),
                Finding::new(
                    FindingKind::NeverAccepted,
                    &op_rules.folder,
                    format!("{op_type_description}: validate.js refused all {} made-up operations that fit its schema; if some should pass, say which in scenarios.json", tally.tried),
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

/// The same for every item of a list.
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

fn describe(payload: &Value, refs: &[ReferenceField]) -> String {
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
            format!("{field} → {}", r.referenced_op_type)
        })
        .collect();
    if pointing.is_empty() {
        text
    } else {
        format!("{text} ({})", pointing.join(", "))
    }
}

fn with_short_hashes(value: &Value) -> Value {
    match value {
        Value::String(text) if text.parse::<OpHash>().is_ok() => {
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

fn accepted(verdict: &Result<Result<(), RulesRejection>, MissingOp>) -> bool {
    matches!(verdict, Ok(Ok(())))
}

fn random_bytes(rng: &mut ChaCha8Rng) -> [u8; 32] {
    std::array::from_fn(|_| rng.random::<u8>())
}
