use serde_json::{Map, Value, json};

use crate::refs;

/// mulberry32: small and seeded, so a run can be repeated.
pub struct Random(u32);

impl Random {
    pub fn new(seed: u32) -> Self {
        Random(seed)
    }

    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }

    pub fn index(&mut self, len: usize) -> usize {
        ((self.next() * len as f64) as usize).min(len.saturating_sub(1))
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.index(list.len())]
    }

    pub fn between(&mut self, min: i64, max: i64) -> i64 {
        min + (self.next() * (max - min + 1) as f64) as i64
    }

    /// A made-up 64-character hex hash or author id.
    pub fn hex(&mut self) -> String {
        (0..8)
            .map(|_| format!("{:08x}", (self.next() * 4_294_967_296.0) as u32))
            .collect()
    }
}

const STRINGS: [&str; 13] = [
    "",
    "a",
    "pomes",
    "  ",
    " x ",
    "Dijous",
    "0",
    "-1",
    "true",
    "null",
    "<b>hola</b>",
    "Ñandú 🍎",
    "l'àvia",
];
const NUMBERS: [f64; 12] = [
    0.0, 1.0, -1.0, 2.0, 3.0, 0.5, -0.5, 7.0, 10.0, 100.0, 1e9, -1e9,
];
const MAX_DEPTH: usize = 8;
// Past MAX_DEPTH only required properties and minItems are filled in, which a
// schema that refers to itself can ask for forever: these stop it, and the
// payload that comes out simply does not fit the schema.
const MAX_REQUIRED_DEPTH: usize = 2 * MAX_DEPTH;
const MAX_VALUES: usize = 2_000;
// A schema can ask for a string or array of any length; past this the payload
// does not fit, instead of filling memory.
const MAX_LENGTH: usize = 1_000;

/// Makes up payloads from an operation type's JSON Schema. Where the schema
/// says `refersTo`, it asks `pick_ref(random, targets, pointer)` for the hash.
pub struct PayloadGenerator<'a, F: FnMut(&mut Random, &[String], &str) -> String> {
    random: &'a mut Random,
    root: &'a Value,
    pick_ref: F,
    values_left: usize,
}

impl<'a, F: FnMut(&mut Random, &[String], &str) -> String> PayloadGenerator<'a, F> {
    pub fn new(random: &'a mut Random, root: &'a Value, pick_ref: F) -> Self {
        PayloadGenerator {
            random,
            root,
            pick_ref,
            values_left: MAX_VALUES,
        }
    }

    pub fn payload(&mut self) -> Value {
        self.values_left = MAX_VALUES;
        self.value(self.root, "", 0)
    }

    fn value(&mut self, raw: &Value, path: &str, depth: usize) -> Value {
        if depth > MAX_REQUIRED_DEPTH || self.values_left == 0 {
            return Value::Null;
        }
        self.values_left -= 1;
        let schema = self.resolve(raw, depth);
        let Value::Object(_) = schema else {
            return self.anything();
        };
        if let Some(targets) = schema.get(refs::KEYWORD).and_then(refs::targets) {
            let at = if path.is_empty() { "/" } else { path };
            return Value::String((self.pick_ref)(self.random, &targets, at));
        }
        if let Some(constant) = schema.get("const") {
            return constant.clone();
        }
        if let Some(Value::Array(options)) = schema.get("enum")
            && !options.is_empty()
        {
            return self.random.pick(options).clone();
        }
        if let Some(Value::Array(examples)) = schema.get("examples")
            && !examples.is_empty()
            // An example that refers to something would point at nothing here;
            // a false alarm only skips the example.
            && !schema.to_string().contains(refs::KEYWORD)
            && self.random.chance(0.3)
        {
            return self.random.pick(examples).clone();
        }
        match self.type_of(&schema).as_str() {
            "object" => self.object(&schema, path, depth),
            "array" => self.array(&schema, path, depth),
            "string" => self.string(&schema),
            "integer" => self.number(&schema, true),
            "number" => self.number(&schema, false),
            "boolean" => Value::Bool(self.random.chance(0.5)),
            "null" => Value::Null,
            _ => self.anything(),
        }
    }

    fn type_of(&mut self, schema: &Value) -> String {
        match schema.get("type") {
            Some(Value::String(kind)) => kind.clone(),
            Some(Value::Array(kinds)) if !kinds.is_empty() => {
                self.random.pick(kinds).as_str().unwrap_or("").to_string()
            }
            _ => {
                let has = |key: &str| schema.get(key).is_some();
                if has("properties") || has("required") {
                    "object"
                } else if has("items") || has("prefixItems") {
                    "array"
                } else if has("minLength") || has("maxLength") || has("pattern") || has("format") {
                    "string"
                } else if has("minimum") || has("maximum") || has("multipleOf") {
                    "number"
                } else {
                    ""
                }
                .to_string()
            }
        }
    }

    fn anything(&mut self) -> Value {
        let options = [
            Value::Null,
            json!(true),
            json!(false),
            json!(0),
            json!(1),
            json!(""),
            json!("a"),
            json!([]),
            json!({}),
        ];
        self.random.pick(&options).clone()
    }

    /// Follows local `$ref`s and folds `allOf`, `oneOf` and `anyOf` into one
    /// schema, picking one branch of the last two.
    fn resolve(&mut self, raw: &Value, depth: usize) -> Value {
        let mut schema = raw.clone();
        for _ in 0..16 {
            let Some(target) = schema
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| self.pointer(reference))
            else {
                break;
            };
            let mut rest = schema.as_object().cloned().unwrap_or_default();
            rest.remove("$ref");
            schema = merge(target, &Value::Object(rest));
        }
        if depth < MAX_DEPTH
            && let Some(Value::Array(parts)) = schema.get("allOf").cloned()
        {
            let mut rest = schema.as_object().cloned().unwrap_or_default();
            rest.remove("allOf");
            schema = Value::Object(rest);
            for part in parts {
                let part = self.resolve(&part, depth + 1);
                schema = merge(schema, &part);
            }
        }
        let branches = schema.get("oneOf").or_else(|| schema.get("anyOf")).cloned();
        if depth < MAX_DEPTH
            && let Some(Value::Array(branches)) = branches
            && !branches.is_empty()
        {
            let branch = self.random.pick(&branches).clone();
            let mut rest = schema.as_object().cloned().unwrap_or_default();
            rest.remove("oneOf");
            rest.remove("anyOf");
            let branch = self.resolve(&branch, depth + 1);
            schema = merge(Value::Object(rest), &branch);
        }
        schema
    }

    fn pointer(&self, reference: &str) -> Option<Value> {
        let path = reference.strip_prefix('#')?;
        self.root.pointer(path).cloned()
    }

    fn object(&mut self, schema: &Value, path: &str, depth: usize) -> Value {
        let required: Vec<String> = schema
            .get("required")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|key| key.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let properties = schema
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut result = Map::new();
        for (key, child) in &properties {
            if required.contains(key) || (depth < MAX_DEPTH && self.random.chance(0.6)) {
                let value = self.value(child, &format!("{path}/{key}"), depth + 1);
                result.insert(key.clone(), value);
            }
        }
        let extra = schema
            .get("additionalProperties")
            .cloned()
            .unwrap_or(Value::Bool(true));
        for key in &required {
            if !result.contains_key(key) {
                let value = self.value(&extra, &format!("{path}/{key}"), depth + 1);
                result.insert(key.clone(), value);
            }
        }
        Value::Object(result)
    }

    fn array(&mut self, schema: &Value, path: &str, depth: usize) -> Value {
        let prefix = schema
            .get("prefixItems")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let min = schema
            .get("minItems")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(MAX_LENGTH as u64) as i64;
        let cap = schema
            .get("maxItems")
            .and_then(Value::as_u64)
            .map(|cap| cap as i64);
        let wanted = if depth >= MAX_DEPTH {
            min
        } else {
            min.max(prefix.len() as i64) + 4
        };
        let max = cap
            .map_or(wanted, |cap| cap.min(wanted))
            .min(MAX_LENGTH as i64)
            .max(min);
        let length = self.random.between(min, max);
        let items = schema.get("items").cloned().unwrap_or(Value::Bool(true));
        let unique = schema.get("uniqueItems") == Some(&Value::Bool(true));
        let mut result: Vec<Value> = Vec::new();
        for index in 0..length as usize {
            let child = prefix.get(index).unwrap_or(&items).clone();
            if child == Value::Bool(false) {
                break;
            }
            let at = format!("{path}/{index}");
            let mut item = self.value(&child, &at, depth + 1);
            for _ in 0..5 {
                if !unique || !result.contains(&item) {
                    break;
                }
                item = self.value(&child, &at, depth + 1);
            }
            result.push(item);
        }
        Value::Array(result)
    }

    fn string(&mut self, schema: &Value) -> Value {
        let text = match schema.get("format").and_then(Value::as_str) {
            Some("date-time") => format!(
                "2026-{:02}-{:02}T{:02}:00:00Z",
                self.random.between(1, 12),
                self.random.between(1, 28),
                self.random.between(0, 23)
            ),
            Some("date") => format!(
                "2026-{:02}-{:02}",
                self.random.between(1, 12),
                self.random.between(1, 28)
            ),
            Some("email") => self
                .random
                .pick(&["marta@exemple.cat", "a@b.c"])
                .to_string(),
            Some("uri" | "url") => self
                .random
                .pick(&["https://einesdebutxaca.cat", "https://exemple.cat/a?b=1"])
                .to_string(),
            _ if self.random.chance(0.15) => self.random.hex(),
            _ if self.random.chance(0.05) => "x".repeat(300),
            _ => self.random.pick(&STRINGS).to_string(),
        };
        let mut characters: Vec<char> = text.chars().collect();
        let min = schema
            .get("minLength")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(MAX_LENGTH as u64) as usize;
        let max = schema
            .get("maxLength")
            .and_then(Value::as_u64)
            .map(|max| max as usize);
        while characters.len() < min {
            characters.push('a');
        }
        if let Some(max) = max {
            characters.truncate(max);
        }
        Value::String(characters.into_iter().collect())
    }

    fn number(&mut self, schema: &Value, integer: bool) -> Value {
        let bound = |keys: [&str; 2]| -> Vec<f64> {
            keys.iter()
                .filter_map(|key| schema.get(*key).and_then(Value::as_f64))
                .collect()
        };
        let low = bound(["minimum", "exclusiveMinimum"]);
        let high = bound(["maximum", "exclusiveMaximum"]);
        let min = low.into_iter().reduce(f64::max).unwrap_or(-1e9);
        let max = high.into_iter().reduce(f64::min).unwrap_or(1e9);
        if min > max {
            return json!(min);
        }
        let mut value = if self.random.chance(0.6) {
            let candidates = [&NUMBERS[..], &[min, max, min + 1.0, max - 1.0]].concat();
            *self.random.pick(&candidates)
        } else {
            min + self.random.next() * (max - min)
        };
        if let Some(step) = schema.get("multipleOf").and_then(Value::as_f64)
            && step > 0.0
        {
            value = (value / step).round() * step;
        }
        if integer {
            value = value.round();
        }
        let value = value.clamp(min, max);
        if integer || value.fract() == 0.0 && value.abs() < 9e15 {
            json!(value as i64)
        } else {
            json!(value)
        }
    }
}

fn merge(base: Value, extra: &Value) -> Value {
    let (Value::Object(mut base), Value::Object(extra)) = (base.clone(), extra) else {
        return base;
    };
    for (key, value) in extra {
        match (key.as_str(), base.get_mut(key)) {
            ("properties", Some(Value::Object(existing))) => {
                if let Value::Object(more) = value {
                    existing.extend(more.clone());
                }
            }
            ("required", Some(Value::Array(existing))) => {
                if let Value::Array(more) = value {
                    existing.extend(more.clone());
                }
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
    Value::Object(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_makes_the_same_payloads() {
        let schema = json!({
            "type": "object",
            "required": ["question", "options"],
            "properties": {
                "question": { "type": "string", "minLength": 1, "maxLength": 80 },
                "options": { "type": "array", "minItems": 2, "maxItems": 5, "items": { "type": "string" } }
            }
        });
        let make = || {
            let mut random = Random::new(7);
            let mut generator =
                PayloadGenerator::new(&mut random, &schema, |_, _, _| String::new());
            (0..20).map(|_| generator.payload()).collect::<Vec<_>>()
        };
        assert_eq!(make(), make());
    }

    #[test]
    fn references_are_filled_by_the_caller() {
        let schema = json!({
            "type": "object",
            "required": ["polls"],
            "properties": {
                "polls": { "type": "array", "minItems": 2, "maxItems": 2, "items": { "type": "string", "refersTo": "create-poll" } }
            }
        });
        let mut random = Random::new(1);
        let mut asked = Vec::new();
        let payload = PayloadGenerator::new(&mut random, &schema, |_, targets, at| {
            asked.push((targets.to_vec(), at.to_string()));
            "the-hash".to_string()
        })
        .payload();
        assert_eq!(payload, json!({ "polls": ["the-hash", "the-hash"] }));
        assert_eq!(
            asked[1],
            (vec!["create-poll".to_string()], "/polls/1".to_string())
        );
    }

    fn payloads(schema: &Value) -> Vec<Value> {
        let mut random = Random::new(3);
        let mut generator = PayloadGenerator::new(&mut random, schema, |_, _, _| String::new());
        (0..20).map(|_| generator.payload()).collect()
    }

    #[test]
    fn a_schema_that_requires_itself_ends() {
        payloads(&json!({
            "type": "object",
            "required": ["left", "right"],
            "properties": { "left": { "$ref": "#" }, "right": { "$ref": "#" } }
        }));
        payloads(&json!({ "type": "array", "minItems": 3, "items": { "$ref": "#" } }));
    }

    #[test]
    fn huge_lengths_are_not_built() {
        for payload in payloads(&json!({ "type": "string", "minLength": 4_000_000_000u64 })) {
            assert!(payload.as_str().unwrap().chars().count() <= MAX_LENGTH);
        }
        for payload in payloads(&json!({ "type": "array", "minItems": 1_000_000_000u64 })) {
            assert!(payload.as_array().unwrap().len() <= MAX_LENGTH);
        }
    }

    #[test]
    fn a_number_with_no_room_does_not_panic() {
        payloads(&json!({ "type": "number", "minimum": 5, "maximum": 1 }));
        payloads(&json!({ "type": "integer", "exclusiveMinimum": 3, "exclusiveMaximum": 2 }));
    }
}
