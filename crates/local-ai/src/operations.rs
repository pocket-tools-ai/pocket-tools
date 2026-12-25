//! What the engine works out over a query's result, since a model this
//! small copies values well but can't add them up. Each operation is a
//! function of its own, as FunctionGemma is best at choosing one by name;
//! the same few for every tool. Its arguments name a query the model already
//! called, a field of what it returned and filters on other fields, which
//! the grammar holds to what is there.

use serde_json::{Map, Value, json};

use crate::Called;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Sum,
    Count,
    Max,
    Min,
    Latest,
    Next,
    List,
}

/// Which fields an operation's `camp` may name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Number,
    Date,
    Any,
    None,
}

impl Operation {
    pub const ALL: [Operation; 7] = [
        Operation::Sum,
        Operation::Count,
        Operation::Max,
        Operation::Min,
        Operation::Latest,
        Operation::Next,
        Operation::List,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Operation::Sum => "suma",
            Operation::Count => "compte",
            Operation::Max => "maxim",
            Operation::Min => "minim",
            Operation::Latest => "mes_recent",
            Operation::Next => "proper",
            Operation::List => "llista",
        }
    }

    pub fn named(name: &str) -> Option<Operation> {
        Operation::ALL.into_iter().find(|op| op.name() == name)
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Operation::Sum => "Suma un camp numèric dels registres d'una consulta que compleixen els filtres.",
            Operation::Count => "Compta els registres d'una consulta que compleixen els filtres.",
            Operation::Max => "El registre d'una consulta amb el valor més alt d'un camp numèric.",
            Operation::Min => "El registre d'una consulta amb el valor més baix d'un camp numèric.",
            Operation::Latest => "El registre més recent fins avui segons un camp de data.",
            Operation::Next => "El proper registre a partir d'avui segons un camp de data.",
            Operation::List => "La llista dels valors d'un camp dels registres que compleixen els filtres.",
        }
    }

    fn field(self) -> Field {
        match self {
            Operation::Sum | Operation::Max | Operation::Min => Field::Number,
            Operation::Latest | Operation::Next => Field::Date,
            Operation::List => Field::Any,
            Operation::Count => Field::None,
        }
    }

    /// How the developer turn declares it, in FunctionGemma's format.
    pub(crate) fn parameters(self) -> &'static str {
        match self.field() {
            Field::None => "{properties:{consulta:{description:<escape><escape>,type:<escape>STRING<escape>},filtres:{description:<escape>camp i valor<escape>,type:<escape>ARRAY<escape>}},required:[<escape>consulta<escape>],type:<escape>OBJECT<escape>}",
            _ => "{properties:{camp:{description:<escape><escape>,type:<escape>STRING<escape>},consulta:{description:<escape><escape>,type:<escape>STRING<escape>},filtres:{description:<escape>camp i valor<escape>,type:<escape>ARRAY<escape>}},required:[<escape>consulta<escape>,<escape>camp<escape>],type:<escape>OBJECT<escape>}",
        }
    }
}

fn records(result: &Value) -> Vec<&Map<String, Value>> {
    match result {
        Value::Array(items) => items.iter().filter_map(Value::as_object).collect(),
        Value::Object(record) => vec![record],
        _ => Vec::new(),
    }
}

fn is_date(value: &Value) -> bool {
    value.as_str().is_some_and(|t| {
        let b = t.as_bytes();
        b.len() == 10 && b[4] == b'-' && b[7] == b'-' && t.chars().filter(char::is_ascii_digit).count() == 8
    })
}

/// The fields of what the queries returned, of the kind `field` asks for.
fn fields(called: &[Called], field: Field) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for call in called {
        for record in records(&call.result) {
            for (key, value) in record {
                let fits = match field {
                    Field::Number => value.is_number(),
                    Field::Date => is_date(value),
                    Field::Any | Field::None => true,
                };
                if fits && !found.contains(key) {
                    found.push(key.clone());
                }
            }
        }
    }
    found
}

/// Each operation's arguments as a JSON schema, `camp` and the filters'
/// fields held to what the queries returned, of the kind the operation
/// works on. Keys alphabetical, as the model writes them.
pub(crate) fn schemas(called: &[Called]) -> Vec<(&'static str, Value)> {
    let queries: Vec<String> = called.iter().map(|c| c.name.clone()).collect();
    let any = fields(called, Field::Any);
    if queries.is_empty() || any.is_empty() {
        return Vec::new();
    }
    let filter = json!({
        "type": "object",
        "properties": { "camp": { "enum": any }, "valor": { "type": "string", "maxLength": 80 } },
        "required": ["camp", "valor"],
        "additionalProperties": false,
    });
    let mut out = Vec::new();
    for op in Operation::ALL {
        let mut properties = Map::new();
        let mut required = vec![json!("consulta")];
        if op.field() != Field::None {
            let fit = fields(called, op.field());
            if fit.is_empty() {
                continue;
            }
            properties.insert("camp".into(), json!({ "enum": fit }));
            required.insert(0, json!("camp"));
        }
        properties.insert("consulta".into(), json!({ "enum": queries }));
        properties.insert("filtres".into(), json!({ "type": "array", "items": filter, "maxItems": 2 }));
        required.push(json!("filtres"));
        out.push((
            op.name(),
            json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false }),
        ));
    }
    out
}

fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_lowercase(),
        other => other.to_string(),
    }
}

fn matches(record: &Map<String, Value>, field: &str, wanted: &str) -> bool {
    let wanted = wanted.trim().to_lowercase();
    match record.get(field) {
        Some(Value::Array(items)) => items.iter().any(|item| as_text(item) == wanted),
        Some(value) => as_text(value) == wanted,
        None => false,
    }
}

/// What the operation answers. `date` is today as YYYY-MM-DD.
pub fn run(op: Operation, args: &Value, called: &[Called], date: &str) -> Value {
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default();
    let (query, field) = (text("consulta"), text("camp"));
    let Some(call) = called.iter().rev().find(|c| c.name == query) else {
        return json!({ "error": format!("no s'ha cridat {query}") });
    };
    let filters = args.get("filtres").and_then(Value::as_array).cloned().unwrap_or_default();
    let kept: Vec<&Map<String, Value>> = records(&call.result)
        .into_iter()
        .filter(|record| {
            filters.iter().all(|f| {
                let camp = f.get("camp").and_then(Value::as_str).unwrap_or_default();
                let valor = f.get("valor").and_then(Value::as_str).unwrap_or_default();
                matches(record, camp, valor)
            })
        })
        .collect();
    let number = |record: &&Map<String, Value>| record.get(field).and_then(Value::as_f64);
    let day = |record: &&Map<String, Value>| record.get(field).and_then(Value::as_str).map(str::to_string);
    let only = |found: Vec<&Map<String, Value>>| match found.as_slice() {
        [one] => Value::Object((*one).clone()),
        [] => json!({ "error": "cap registre" }),
        _ => json!({ "error": "més d'un registre", "registres": found }),
    };
    match op {
        Operation::Count => json!({ "resultat": kept.len() }),
        Operation::Sum => {
            let total: f64 = kept.iter().filter_map(number).sum();
            json!({ "resultat": (total * 100.0).round() / 100.0 })
        }
        Operation::List => Value::Array(kept.iter().filter_map(|r| r.get(field).cloned()).collect()),
        Operation::Max | Operation::Min => {
            let values = kept.iter().filter_map(number);
            let best = if op == Operation::Max {
                values.fold(f64::MIN, f64::max)
            } else {
                values.fold(f64::MAX, f64::min)
            };
            only(kept.into_iter().filter(|r| number(r) == Some(best)).collect())
        }
        Operation::Latest | Operation::Next => {
            let latest = op == Operation::Latest;
            let dated: Vec<(String, &Map<String, Value>)> = kept
                .into_iter()
                .filter_map(|r| day(&r).map(|d| (d, r)))
                .filter(|(d, _)| if latest { d.as_str() <= date } else { d.as_str() >= date })
                .collect();
            let days = dated.iter().map(|(d, _)| d);
            let best = if latest { days.max() } else { days.min() };
            match best.cloned() {
                Some(best) => only(dated.into_iter().filter(|(d, _)| *d == best).map(|(_, r)| r).collect()),
                None => json!({ "error": "cap registre" }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payments() -> Vec<Called> {
        vec![Called {
            args: None,
            name: "pagaments".into(),
            result: json!([
                { "concepte": "Súper", "euros": 62.40, "pagat_per": "Pau", "data": "2026-12-02" },
                { "concepte": "Llum", "euros": 91.00, "pagat_per": "jo", "data": "2026-12-05" },
                { "concepte": "Sopar", "euros": 84.50, "pagat_per": "Pau", "data": "2026-12-12" },
                { "concepte": "Súper", "euros": 47.10, "pagat_per": "Pau", "data": "2026-12-19" },
            ]),
        }]
    }

    fn calc(op: Operation, field: &str, filters: Value) -> Value {
        let args = json!({ "consulta": "pagaments", "camp": field, "filtres": filters });
        run(op, &args, &payments(), "2026-12-10")
    }

    #[test]
    fn the_engine_works_out_what_the_model_only_names() {
        let pau = json!([{ "camp": "pagat_per", "valor": "pau" }]);
        assert_eq!(calc(Operation::Sum, "euros", pau.clone()), json!({ "resultat": 194.0 }));
        assert_eq!(calc(Operation::Count, "", pau.clone()), json!({ "resultat": 3 }));
        assert_eq!(calc(Operation::List, "concepte", pau), json!(["Súper", "Sopar", "Súper"]));
        assert_eq!(calc(Operation::Max, "euros", json!([]))["concepte"], "Llum");
        assert_eq!(calc(Operation::Latest, "data", json!([]))["concepte"], "Llum");
        assert_eq!(calc(Operation::Next, "data", json!([]))["concepte"], "Sopar");
    }

    #[test]
    fn each_operation_is_offered_only_the_fields_it_can_work_on() {
        let schemas = schemas(&payments());
        assert_eq!(schemas.len(), 7);
        let (_, sum) = &schemas[0];
        assert_eq!(sum["properties"]["camp"]["enum"], json!(["euros"]));
        let (_, latest) = &schemas[4];
        assert_eq!(latest["properties"]["camp"]["enum"], json!(["data"]));
    }
}
