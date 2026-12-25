//! What works answers out over the queries' results, since a model this
//! small copies values well but can't add them up. Three ways, to compare:
//! named functions the engine implements (`suma`, `compte`…), a jq filter
//! run by jaq, or SQL run by SQLite over tables made of the results. Each
//! is offered to the model as FunctionGemma functions whose arguments are
//! held by a grammar, in llama.cpp's GBNF or llguidance's Lark.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Called, operations::Operation};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Calculator {
    Functions,
    Jq,
    Sql,
}

impl Calculator {
    pub fn named(name: &str) -> Option<Calculator> {
        match name {
            "functions" => Some(Calculator::Functions),
            "jq" => Some(Calculator::Jq),
            "sql" => Some(Calculator::Sql),
            _ => None,
        }
    }

    /// The function names this calculator answers to.
    pub(crate) fn names(self) -> Vec<&'static str> {
        match self {
            Calculator::Functions => Operation::ALL.iter().map(|op| op.name()).collect(),
            Calculator::Jq => vec!["jq"],
            Calculator::Sql => vec!["sql"],
        }
    }

    pub(crate) fn declarations(self) -> String {
        let declare = |name: &str, description: &str, parameters: &str| {
            format!("<start_function_declaration>declaration:{name}{{description:<escape>{description}<escape>,parameters:{parameters}}}<end_function_declaration>")
        };
        match self {
            Calculator::Functions => Operation::ALL.iter().map(|op| declare(op.name(), op.description(), op.parameters())).collect(),
            Calculator::Jq => declare(
                "jq",
                "Executa un filtre jq sobre el que ha tornat una consulta, per calcular, filtrar o comptar.",
                "{properties:{consulta:{description:<escape><escape>,type:<escape>STRING<escape>},filtre:{description:<escape>filtre jq<escape>,type:<escape>STRING<escape>}},required:[<escape>consulta<escape>,<escape>filtre<escape>],type:<escape>OBJECT<escape>}",
            ),
            Calculator::Sql => declare(
                "sql",
                "Executa una consulta SQL de SQLite: cada consulta cridada és una taula amb el seu nom i els seus camps com a columnes.",
                "{properties:{sql:{description:<escape>SELECT …<escape>,type:<escape>STRING<escape>}},required:[<escape>sql<escape>],type:<escape>OBJECT<escape>}",
            ),
        }
    }

    /// The declarations as JSON schemas, for formats that declare in JSON.
    pub(crate) fn json_declarations(self) -> Vec<(&'static str, &'static str, Value)> {
        let text = |description: &str| json!({ "type": "string", "description": description });
        match self {
            Calculator::Functions => Operation::ALL
                .iter()
                .map(|op| {
                    let filter = json!({ "type": "array", "description": "camp i valor", "items": { "type": "object", "properties": { "camp": text(""), "valor": text("") } } });
                    (op.name(), op.description(), json!({ "type": "object", "properties": { "camp": text(""), "consulta": text(""), "filtres": filter }, "required": ["consulta"] }))
                })
                .collect(),
            Calculator::Jq => vec![(
                "jq",
                "Executa un filtre jq sobre el que ha tornat una consulta, per calcular, filtrar o comptar.",
                json!({ "type": "object", "properties": { "consulta": text(""), "filtre": text("filtre jq") }, "required": ["consulta", "filtre"] }),
            )],
            Calculator::Sql => vec![(
                "sql",
                "Executa una consulta SQL de SQLite: cada consulta cridada és una taula amb el seu nom i els seus camps com a columnes.",
                json!({ "type": "object", "properties": { "sql": text("SELECT …") }, "required": ["sql"] }),
            )],
        }
    }

    /// The JSON schema of each function's arguments, given what the model
    /// may name; keys alphabetical, as the model writes them.
    pub(crate) fn schemas(self, called: &[Called]) -> Vec<(&'static str, Value)> {
        let queries: Vec<String> = called.iter().map(|c| c.name.clone()).collect();
        if queries.is_empty() {
            return Vec::new();
        }
        let program = json!({ "type": "string", "minLength": 1, "maxLength": 300 });
        match self {
            Calculator::Functions => crate::operations::schemas(called),
            Calculator::Jq => vec![(
                "jq",
                json!({ "type": "object", "properties": { "consulta": { "enum": queries }, "filtre": program }, "required": ["consulta", "filtre"], "additionalProperties": false }),
            )],
            Calculator::Sql => vec![(
                "sql",
                json!({ "type": "object", "properties": { "sql": program }, "required": ["sql"], "additionalProperties": false }),
            )],
        }
    }

    pub fn run(self, name: &str, args: &Value, called: &[Called], date: &str) -> Value {
        match self {
            Calculator::Functions => match Operation::named(name) {
                Some(op) => crate::operations::run(op, args, called, date),
                None => json!({ "error": format!("no hi ha {name}") }),
            },
            Calculator::Jq => {
                let query = args.get("consulta").and_then(Value::as_str).unwrap_or_default();
                let filter = args.get("filtre").and_then(Value::as_str).unwrap_or_default();
                match called.iter().rev().find(|c| c.name == query) {
                    Some(call) => run_jq(filter, &call.result),
                    None => json!({ "error": format!("no s'ha cridat {query}") }),
                }
            }
            Calculator::Sql => run_sql(args.get("sql").and_then(Value::as_str).unwrap_or_default(), called),
        }
    }
}

/// A computation as the training examples say it, whichever calculator
/// will write it: what `specs.py` emits.
#[derive(Clone, Debug, Deserialize)]
pub struct Computation {
    pub op: String,
    pub consulta: String,
    #[serde(default)]
    pub camp: Option<String>,
    #[serde(default)]
    pub filtres: Vec<Filter>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Filter {
    pub camp: String,
    pub valor: Value,
    /// `conté`: the field's text has the word; `des_de` and `fins_a`: the
    /// field is that value or later, or earlier; otherwise it is the value.
    #[serde(default)]
    pub op: String,
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl Computation {
    /// The call that does it: the function's name and its arguments.
    pub fn call(&self, calculator: Calculator, date: &str) -> (String, Value) {
        match calculator {
            Calculator::Functions => {
                let mut args = Map::new();
                if let Some(camp) = &self.camp {
                    args.insert("camp".into(), json!(camp));
                }
                args.insert("consulta".into(), json!(self.consulta));
                let filters: Vec<Value> = self.filtres.iter().map(|f| json!({ "camp": f.camp, "valor": plain(&f.valor) })).collect();
                args.insert("filtres".into(), Value::Array(filters));
                (self.op.clone(), Value::Object(args))
            }
            Calculator::Jq => ("jq".into(), json!({ "consulta": self.consulta, "filtre": self.jq(date) })),
            Calculator::Sql => ("sql".into(), json!({ "sql": self.sql(date) })),
        }
    }

    fn jq(&self, date: &str) -> String {
        let mut conditions: Vec<String> = self
            .filtres
            .iter()
            .map(|f| match f.op.as_str() {
                "conté" => format!("(.{} | ascii_downcase | contains({}))", f.camp, Value::String(plain(&f.valor).to_lowercase())),
                "des_de" => format!(".{} >= {}", f.camp, f.valor),
                "fins_a" => format!(".{} <= {}", f.camp, f.valor),
                _ => format!(".{} == {}", f.camp, f.valor),
            })
            .collect();
        let camp = self.camp.clone().unwrap_or_default();
        match self.op.as_str() {
            "mes_recent" => conditions.push(format!(".{camp} <= \"{date}\"")),
            "proper" => conditions.push(format!(".{camp} >= \"{date}\"")),
            _ => {}
        }
        let selected = if conditions.is_empty() {
            ".[]".to_string()
        } else {
            format!(".[] | select({})", conditions.join(" and "))
        };
        match self.op.as_str() {
            "busca" => format!("[{selected}]"),
            "suma" => format!("[{selected} | .{camp}] | add * 100 | round / 100"),
            "compte" => format!("[{selected}] | length"),
            "llista" => format!("[{selected} | .{camp}]"),
            "maxim" => format!("[{selected}] | max_by(.{camp})"),
            "minim" => format!("[{selected}] | min_by(.{camp})"),
            "mes_recent" => format!("[{selected}] | max_by(.{camp})"),
            "proper" => format!("[{selected}] | min_by(.{camp})"),
            other => format!("error(\"{other}\")"),
        }
    }

    fn sql(&self, date: &str) -> String {
        let literal = |value: &Value| match value {
            Value::String(text) => format!("'{}'", text.replace('\'', "''")),
            Value::Bool(yes) => (if *yes { "1" } else { "0" }).to_string(),
            other => other.to_string(),
        };
        let mut conditions: Vec<String> = self
            .filtres
            .iter()
            .map(|f| match f.op.as_str() {
                "conté" => format!("{} LIKE {}", f.camp, literal(&Value::String(format!("%{}%", plain(&f.valor))))),
                "des_de" => format!("{} >= {}", f.camp, literal(&f.valor)),
                "fins_a" => format!("{} <= {}", f.camp, literal(&f.valor)),
                _ => format!("{} = {}", f.camp, literal(&f.valor)),
            })
            .collect();
        let camp = self.camp.clone().unwrap_or_default();
        match self.op.as_str() {
            "mes_recent" => conditions.push(format!("{camp} <= '{date}'")),
            "proper" => conditions.push(format!("{camp} >= '{date}'")),
            _ => {}
        }
        let filter = if conditions.is_empty() { String::new() } else { format!(" WHERE {}", conditions.join(" AND ")) };
        let table = &self.consulta;
        match self.op.as_str() {
            "busca" => format!("SELECT * FROM {table}{filter}"),
            "suma" => format!("SELECT ROUND(SUM({camp}), 2) AS total FROM {table}{filter}"),
            "compte" => format!("SELECT COUNT(*) AS total FROM {table}{filter}"),
            "llista" => format!("SELECT {camp} FROM {table}{filter}"),
            "maxim" | "mes_recent" => format!("SELECT * FROM {table}{filter} ORDER BY {camp} DESC LIMIT 1"),
            "minim" | "proper" => format!("SELECT * FROM {table}{filter} ORDER BY {camp} ASC LIMIT 1"),
            other => format!("SELECT '{other}'"),
        }
    }
}

pub(crate) fn run_jq(filter: &str, input: &Value) -> Value {
    use jaq_core::{
        Compiler, Ctx, Vars, data,
        load::{Arena, File, Loader},
        unwrap_valr,
    };
    use jaq_json::Val;

    let defs = jaq_core::defs().chain(jaq_std::defs()).chain(jaq_json::defs());
    let funs = jaq_core::funs().chain(jaq_std::funs()).chain(jaq_json::funs());
    let loader = Loader::new(defs);
    let arena = Arena::default();
    let modules = match loader.load(&arena, File { code: filter, path: () }) {
        Ok(modules) => modules,
        Err(_) => return json!({ "error": "el filtre jq no és vàlid" }),
    };
    let compiled = match Compiler::default().with_funs(funs).compile(modules) {
        Ok(compiled) => compiled,
        Err(_) => return json!({ "error": "el filtre jq no compila" }),
    };
    let Ok(input) = serde_json::from_value::<Val>(input.clone()) else {
        return json!({ "error": "dades no llegibles" });
    };
    let ctx = Ctx::<data::JustLut<Val>>::new(&compiled.lut, Vars::new([]));
    let mut outputs = Vec::new();
    for output in compiled.id.run((ctx, input)).map(unwrap_valr).take(100) {
        match output {
            Ok(value) => outputs.push(serde_json::from_str(&value.to_string()).unwrap_or(Value::Null)),
            Err(error) => return json!({ "error": format!("{error}") }),
        }
    }
    match outputs.len() {
        1 => outputs.remove(0),
        _ => Value::Array(outputs),
    }
}

fn run_sql(sql: &str, called: &[Called]) -> Value {
    let Ok(db) = rusqlite::Connection::open_in_memory() else {
        return json!({ "error": "sense base de dades" });
    };
    for call in called {
        let Value::Array(rows) = &call.result else { continue };
        let mut columns: Vec<String> = Vec::new();
        for row in rows.iter().filter_map(Value::as_object) {
            for key in row.keys() {
                if !columns.contains(key) {
                    columns.push(key.clone());
                }
            }
        }
        if columns.is_empty() {
            continue;
        }
        let quoted: Vec<String> = columns.iter().map(|c| format!("\"{c}\"")).collect();
        if db.execute(&format!("CREATE TABLE \"{}\" ({})", call.name, quoted.join(", ")), []).is_err() {
            continue;
        }
        let marks = vec!["?"; columns.len()].join(", ");
        let insert = format!("INSERT INTO \"{}\" VALUES ({marks})", call.name);
        for row in rows.iter().filter_map(Value::as_object) {
            let values: Vec<rusqlite::types::Value> = columns
                .iter()
                .map(|c| match row.get(c) {
                    Some(Value::String(text)) => rusqlite::types::Value::Text(text.clone()),
                    Some(Value::Number(n)) if n.is_i64() => rusqlite::types::Value::Integer(n.as_i64().unwrap()),
                    Some(Value::Number(n)) => rusqlite::types::Value::Real(n.as_f64().unwrap_or_default()),
                    Some(Value::Bool(yes)) => rusqlite::types::Value::Integer(i64::from(*yes)),
                    Some(Value::Null) | None => rusqlite::types::Value::Null,
                    Some(other) => rusqlite::types::Value::Text(other.to_string()),
                })
                .collect();
            let _ = db.execute(&insert, rusqlite::params_from_iter(values));
        }
    }
    let mut statement = match db.prepare(sql) {
        Ok(statement) if statement.readonly() => statement,
        Ok(_) => return json!({ "error": "només es pot llegir" }),
        Err(error) => return json!({ "error": error.to_string() }),
    };
    let names: Vec<String> = statement.column_names().map(|n| n.to_string()).collect();
    let rows = statement.query_map([], |row| {
        let mut record = Map::new();
        for (i, name) in names.iter().enumerate() {
            let value = match row.get_ref(i)? {
                rusqlite::types::ValueRef::Null => Value::Null,
                rusqlite::types::ValueRef::Integer(n) => json!(n),
                rusqlite::types::ValueRef::Real(x) => json!(x),
                rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                rusqlite::types::ValueRef::Blob(_) => Value::Null,
            };
            record.insert(name.clone(), value);
        }
        Ok(Value::Object(record))
    });
    match rows {
        Ok(rows) => Value::Array(rows.take(100).filter_map(Result::ok).collect()),
        Err(error) => json!({ "error": error.to_string() }),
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
                { "concepte": "Súper", "euros": 62.40, "pagat_per": "Pau", "data": "2026-12-02", "pagat": true },
                { "concepte": "Llum", "euros": 91.00, "pagat_per": "jo", "data": "2026-12-05", "pagat": false },
                { "concepte": "Sopar", "euros": 84.50, "pagat_per": "Pau", "data": "2026-12-12", "pagat": true },
                { "concepte": "Súper", "euros": 47.10, "pagat_per": "Pau", "data": "2026-12-19", "pagat": true },
            ]),
        }]
    }

    fn each(computation: &str) -> Vec<Value> {
        let computation: Computation = serde_json::from_str(computation).unwrap();
        [Calculator::Functions, Calculator::Jq, Calculator::Sql]
            .into_iter()
            .map(|calculator| {
                let (name, args) = computation.call(calculator, "2026-12-10");
                calculator.run(&name, &args, &payments(), "2026-12-10")
            })
            .collect()
    }

    #[test]
    fn the_three_calculators_reach_the_same_answers() {
        let sum = each(r#"{"op":"suma","consulta":"pagaments","camp":"euros","filtres":[{"camp":"pagat_per","valor":"Pau"}]}"#);
        assert_eq!(sum, [json!({ "resultat": 194.0 }), json!(194.0), json!([{ "total": 194.0 }])]);
        let count = each(r#"{"op":"compte","consulta":"pagaments","filtres":[{"camp":"pagat","valor":true}]}"#);
        assert_eq!(count, [json!({ "resultat": 3 }), json!(3), json!([{ "total": 3 }])]);
        let next = each(r#"{"op":"proper","consulta":"pagaments","camp":"data"}"#);
        assert!(next.iter().all(|v| v.to_string().contains("Sopar")), "{next:?}");
        let list = each(r#"{"op":"llista","consulta":"pagaments","camp":"concepte","filtres":[{"camp":"pagat_per","valor":"Pau"}]}"#);
        assert_eq!(list[1], json!(["Súper", "Sopar", "Súper"]));
    }

    #[test]
    fn a_bad_program_answers_with_an_error_the_model_can_read() {
        assert!(Calculator::Jq.run("jq", &json!({ "consulta": "pagaments", "filtre": "[.[" }), &payments(), "").get("error").is_some());
        assert!(Calculator::Sql.run("sql", &json!({ "sql": "DELETE FROM pagaments" }), &payments(), "").get("error").is_some());
    }
}
