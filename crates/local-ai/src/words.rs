//! A plan written in words instead of jq: one line saying which queries are
//! read, then one line per field of the answer, each a short Catalan phrase
//! such as `total: suma import de despeses on categoria és "sopars"`.
//!
//! Small models keep more of what they know when what they write reads like
//! the language of the question, and a person can read the plan back to see
//! what was understood. The phrases are compiled to the jq filter the engine
//! already runs, so nothing else changes.

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;

use crate::plan::{Offered, Plan, PlanAsk};

pub const SYSTEM: &str = "Respons preguntes sobre les dades d'unes eines escrivint un pla. La primera línia diu quines consultes llegeixes; després, una línia per cada camp de la resposta, que diu com es calcula: compta, suma, mitjana, llista, hi ha, o un camp d'un registre. Si cap consulta té la informació, el pla és: res";

pub const DECLINED: &str = "res";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Date,
    Number,
    Bool,
    List,
    Other,
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().filter(|c| c.is_ascii_digit()).count() == 8
}

/// Each field the query's records have, with what it holds.
fn fields(query: &Offered) -> Vec<(String, Kind)> {
    let mut names: Vec<&String> = Vec::new();
    for record in query.records.iter().filter_map(Value::as_object) {
        for key in record.keys() {
            if !names.contains(&key) {
                names.push(key);
            }
        }
    }
    names
        .into_iter()
        .map(|name| {
            let values: Vec<&Value> = query.records.iter().filter_map(|r| r.get(name.as_str())).filter(|v| !v.is_null()).collect();
            let kind = if values.is_empty() {
                Kind::Other
            } else if values.iter().all(|v| v.as_str().is_some_and(is_date)) {
                Kind::Date
            } else if values.iter().all(|v| v.is_string()) {
                Kind::Text
            } else if values.iter().all(|v| v.is_number()) {
                Kind::Number
            } else if values.iter().all(|v| v.is_boolean()) {
                Kind::Bool
            } else if values.iter().all(|v| v.is_array()) {
                Kind::List
            } else {
                Kind::Other
            };
            (name.clone(), kind)
        })
        .collect()
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

fn any_of(names: &[&str]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    Some(format!("({})", names.iter().map(|n| quoted(n)).collect::<Vec<_>>().join(" | ")))
}

/// What the model may write until it has said which queries it reads.
pub fn choosing_grammar(ask: &PlanAsk, may_decline: bool) -> String {
    let queries: Vec<String> = ask.queries.iter().map(|q| quoted(&q.name)).collect();
    let decline = if may_decline { " | \"res\"" } else { "" };
    format!("root ::= \"llegeix \" query (\", \" query)? \"\\n\" [a-zA-Z_] [^\\x00]*{decline}\nquery ::= {}\n", queries.join(" | "))
}

/// The whole plan once the queries are `chosen`: one line per field of the
/// answer, in the schema's order, each held to phrases that give what the
/// field's type takes, over fields that hold what the phrase needs. A sum
/// of a text, or a text where a number is asked, can't be written.
pub fn plan_grammar(ask: &PlanAsk, chosen: &[String]) -> String {
    let mut rules = String::new();
    let (mut number, mut text, mut boolean, mut list) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, query) in ask.queries.iter().filter(|q| chosen.contains(&q.name)).enumerate() {
        let fields = fields(query);
        let of = |kinds: &[Kind]| -> Vec<&str> { fields.iter().filter(|(_, k)| kinds.contains(k)).map(|(n, _)| n.as_str()).collect() };
        let name = quoted(&query.name);
        let from = quoted(&format!(" de {}", query.name));
        let mut conds: Vec<String> = Vec::new();
        if let Some(f) = any_of(&of(&[Kind::Text, Kind::Other])) {
            conds.push(format!("{f} (\" és \" | \" no és \" | \" conté \") string"));
        }
        if let Some(f) = any_of(&of(&[Kind::Date])) {
            conds.push(format!("{f} (\" és \" string | \" des de \" string (\" fins a \" string)? | \" fins a \" string | \" abans de \" string | \" després de \" string)"));
        }
        if let Some(f) = any_of(&of(&[Kind::Number])) {
            let other = any_of(&of(&[Kind::Number])).unwrap();
            conds.push(format!("{f} (\" és \" | \" no és \" | \" més gran que \" | \" més petit que \" | \" com a mínim \" | \" com a màxim \") (number | {other})"));
        }
        if let Some(f) = any_of(&of(&[Kind::Bool])) {
            conds.push(format!("\"no \"? {f}"));
        }
        if let Some(f) = any_of(&of(&[Kind::List])) {
            conds.push(format!("{f} \" inclou \" string"));
        }
        rules.push_str(&format!("cond{i} ::= {}\n", if conds.is_empty() { "\"\\x00\"".to_string() } else { conds.join(" | ") }));
        rules.push_str(&format!("where{i} ::= (\" on \" cond{i} (\" i \" cond{i})*)?\n"));
        let mut most: Vec<String> = Vec::new();
        if let Some(f) = any_of(&of(&[Kind::Number])) {
            most.push(format!("{f} (\" més gran\" | \" més petit\")"));
        }
        if let Some(f) = any_of(&of(&[Kind::Date])) {
            most.push(format!("{f} (\" més recent\" | \" més antic\")"));
        }
        // A field of one record: the first that fits, or the one with the
        // most or the least of another field.
        let one = |held: &[Kind]| -> Option<String> {
            let f = any_of(&of(held))?;
            let by = if most.is_empty() { String::new() } else { format!(" | {from} \" amb \" ({})", most.join(" | ")) };
            Some(format!("{f} (\" del primer\" {from}{by}) where{i}"))
        };
        number.push(format!("\"compta \" {name} where{i}"));
        if let Some(f) = any_of(&of(&[Kind::Text, Kind::Date, Kind::Number, Kind::Other])) {
            number.push(format!("\"compta \" {f} \" diferents\" {from} where{i}"));
        }
        if let Some(f) = any_of(&of(&[Kind::Number])) {
            number.push(format!("(\"suma \" | \"mitjana \") {f} {from} where{i}"));
        }
        number.extend(one(&[Kind::Number, Kind::Other]));
        text.extend(one(&[Kind::Text, Kind::Date, Kind::Other]));
        boolean.push(format!("\"hi ha \" (\"més de \" number \" \")? {name} where{i}"));
        boolean.extend(one(&[Kind::Bool]));
        if let Some(f) = any_of(&of(&[Kind::Text, Kind::Date, Kind::Number, Kind::Other])) {
            list.push(format!("\"llista \" \"sense repetir \"? {f} {from} where{i}"));
        }
        list.extend(one(&[Kind::List]));
    }
    rules.push_str(&format!("number-of ::= {}\n", number.join(" | ")));
    rules.push_str(&format!("text-of ::= {}\n", if text.is_empty() { number.join(" | ") } else { text.join(" | ") }));
    rules.push_str(&format!("boolean-of ::= {}\n", boolean.join(" | ")));
    rules.push_str(&format!("list-of ::= {}\n", if list.is_empty() { number.join(" | ") } else { list.join(" | ") }));
    rules.push_str("string ::= \"\\\"\" [^\"\\n\\x00]* \"\\\"\"\nnumber ::= \"-\"? [0-9]+ (\".\" [0-9]+)?\n");
    let empty = serde_json::Map::new();
    let properties = ask.schema.get("properties").and_then(Value::as_object).unwrap_or(&empty);
    let lines: Vec<String> = properties
        .iter()
        .map(|(key, kind)| {
            let of = match kind.get("type").and_then(Value::as_str) {
                Some("integer" | "number") => "number-of",
                Some("boolean") => "boolean-of",
                Some("array") => "list-of",
                _ => "text-of",
            };
            format!("{} {of}", quoted(&format!("{key}: ")))
        })
        .collect();
    let listed = chosen.join(", ");
    format!("root ::= {} {}\n{rules}", quoted(&format!("llegeix {listed}\n")), lines.join(" \"\\n\" "))
}

struct Cursor<'a> {
    rest: &'a str,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, prefix: &str) -> bool {
        match self.rest.strip_prefix(prefix) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn word(&mut self) -> Result<&'a str> {
        let end = self.rest.find(' ').unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        if word.is_empty() || !word.chars().all(|c| c.is_alphanumeric() || c == '_') {
            bail!("a name was expected at: {}", self.rest);
        }
        self.rest = rest;
        Ok(word)
    }

    /// A text in quotes, a number, or a field's name, as jq writes it.
    fn value(&mut self, lowered: bool) -> Result<String> {
        if let Some(rest) = self.rest.strip_prefix('"') {
            let end = rest.find('"').context("a text is left open")?;
            let text = &rest[..end];
            self.rest = &rest[end + 1..];
            let text = if lowered && !is_date(text) { text.to_lowercase() } else { text.to_string() };
            return Ok(Value::String(text).to_string());
        }
        let word_end = self.rest.find(' ').unwrap_or(self.rest.len());
        let word = &self.rest[..word_end];
        if word.parse::<f64>().is_ok() {
            self.rest = &self.rest[word_end..];
            return Ok(word.to_string());
        }
        Ok(format!(".{}", self.word()?))
    }

    fn condition(&mut self) -> Result<String> {
        if self.take("no ") {
            return Ok(format!("(.{} | not)", self.word()?));
        }
        let field = self.word()?;
        let compared = [(" des de ", ">="), (" fins a ", "<="), (" abans de ", "<"), (" després de ", ">"), (" més gran que ", ">"), (" més petit que ", "<"), (" com a mínim ", ">="), (" com a màxim ", "<=")];
        for (said, sign) in [(" no és ", "!="), (" és ", "==")] {
            if self.take(said) {
                let text = self.rest.starts_with('"');
                let value = self.value(true)?;
                let dated = text && value.len() == 12 && is_date(&value[1..11]);
                return Ok(if text && !dated { format!("(.{field} | ascii_downcase) {sign} {value}") } else { format!(".{field} {sign} {value}") });
            }
        }
        if self.take(" conté ") {
            return Ok(format!("(.{field} | ascii_downcase | contains({}))", self.value(true)?));
        }
        if self.take(" inclou ") {
            return Ok(format!("any(.{field}[]; ascii_downcase == {})", self.value(true)?));
        }
        for (said, sign) in compared {
            if self.take(said) {
                let mut out = format!(".{field} {sign} {}", self.value(false)?);
                if said == " des de " && self.take(" fins a ") {
                    out.push_str(&format!(" and .{field} <= {}", self.value(false)?));
                }
                return Ok(out);
            }
        }
        Ok(format!(".{field}"))
    }

    /// ` on a i b`, as ` | select(a and b)`; nothing when all records fit.
    fn selected(&mut self) -> Result<String> {
        if !self.take(" on ") {
            return Ok(String::new());
        }
        let mut conditions = vec![self.condition()?];
        while self.take(" i ") {
            conditions.push(self.condition()?);
        }
        Ok(format!(" | select({})", conditions.join(" and ")))
    }

    /// The phrase of one field of the answer, as a jq expression, and the
    /// records it is worked out from, as another.
    fn phrase(&mut self, queries: &mut Vec<String>) -> Result<(String, String)> {
        let before = self.rest;
        let expression = self.expression(queries)?;
        let phrase = &before[..before.len() - self.rest.len()];
        let query = queries.iter().rev().find(|q| phrase.split(' ').any(|word| word == q.as_str())).cloned().unwrap_or_default();
        let selected = match phrase.find(" on ") {
            Some(at) => Cursor { rest: &phrase[at..] }.selected()?,
            None => String::new(),
        };
        Ok((expression, format!("[.{query}[]{selected}]")))
    }

    fn expression(&mut self, queries: &mut Vec<String>) -> Result<String> {
        let mut read = |cursor: &mut Cursor<'a>| -> Result<&'a str> {
            let query = cursor.word()?;
            if !queries.iter().any(|q| q == query) {
                queries.push(query.to_string());
            }
            Ok(query)
        };
        if self.take("compta ") {
            let counted = self.word()?;
            if self.take(" diferents de ") {
                let query = read(self)?;
                return Ok(format!("([.{query}[]{} | .{counted}] | unique | length)", self.selected()?));
            }
            if !queries.iter().any(|q| q == counted) {
                queries.push(counted.to_string());
            }
            return Ok(format!("([.{counted}[]{}] | length)", self.selected()?));
        }
        if self.take("hi ha ") {
            let over = if self.take("més de ") {
                let n = self.value(false)?;
                if !self.take(" ") {
                    bail!("a query was expected at: {}", self.rest);
                }
                n
            } else {
                "0".to_string()
            };
            let query = read(self)?;
            return Ok(format!("(([.{query}[]{}] | length) > {over})", self.selected()?));
        }
        for (said, ending) in [("suma ", " | add) // 0)"), ("mitjana ", " | if length == 0 then null else add / length end))"), ("llista sense repetir ", " | unique))"), ("llista ", "))")] {
            if self.take(said) {
                let field = self.word()?;
                if !self.take(" de ") {
                    bail!("« de » was expected at: {}", self.rest);
                }
                let query = read(self)?;
                return Ok(format!("(([.{query}[]{} | .{field}]{ending}", self.selected()?));
            }
        }
        let field = self.word()?;
        if self.take(" del primer de ") {
            let query = read(self)?;
            return Ok(format!("([.{query}[]{}][0] | .{field})", self.selected()?));
        }
        if self.take(" de ") {
            let query = read(self)?;
            if !self.take(" amb ") {
                bail!("« amb » was expected at: {}", self.rest);
            }
            let by = self.word()?;
            let pick = if self.take(" més gran") || self.take(" més recent") {
                "max_by"
            } else if self.take(" més petit") || self.take(" més antic") {
                "min_by"
            } else {
                bail!("« més gran » or « més petit » was expected at: {}", self.rest);
            };
            return Ok(format!("([.{query}[]{}] | {pick}(.{by}) | .{field})", self.selected()?));
        }
        bail!("not a phrase: {field}{}", self.rest)
    }
}

/// The other things a phrase that gives a number could have meant over the
/// same records: their count, or the sum or the average of a number field.
/// Which of these a question wants is what a small model most often gets
/// wrong, and a person can't fix it by asking again: they are offered to be
/// chosen with one tap.
pub fn alternatives(phrase: &str, ask: &PlanAsk) -> Vec<String> {
    let (said, rest) = match phrase.split_once(' ') {
        Some((said @ ("compta" | "suma" | "mitjana"), rest)) => (said, rest),
        _ => return Vec::new(),
    };
    let (field, rest) = match said {
        "compta" if rest.contains(" diferents de ") => return Vec::new(),
        "compta" => (None, rest),
        _ => match rest.split_once(" de ") {
            Some((field, rest)) => (Some(field), rest),
            None => return Vec::new(),
        },
    };
    let query = rest.split(' ').next().unwrap_or_default();
    let Some(offered) = ask.queries.iter().find(|q| q.name == query) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if field.is_some() {
        out.push(format!("compta {rest}"));
    }
    for (name, _) in fields(offered).iter().filter(|(_, kind)| *kind == Kind::Number) {
        for other in ["suma", "mitjana"] {
            if (other, Some(name.as_str())) != (said, field) {
                out.push(format!("{other} {name} de {rest}"));
            }
        }
    }
    out
}

/// The plan the words say, with its filter in jq.
pub fn compile(text: &str) -> Result<Plan> {
    Ok(read(text)?.0)
}

/// The plan the words say, and how each field of the answer is come to.
pub fn read(text: &str) -> Result<(Plan, Vec<Reading>)> {
    let text = text.trim();
    if text == DECLINED {
        return Ok((Plan { consultes: Vec::new(), filtre: None }, Vec::new()));
    }
    let mut readings = Vec::new();
    let mut lines = text.lines();
    let consultes: Vec<String> = lines
        .next()
        .and_then(|line| line.strip_prefix("llegeix "))
        .context("the first line says which queries are read")?
        .split(", ")
        .map(str::to_string)
        .collect();
    let mut named = consultes.clone();
    let mut entries = Vec::new();
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let (key, phrase) = line.split_once(": ").with_context(|| format!("not « field: phrase »: {line}"))?;
        let mut cursor = Cursor { rest: phrase.trim_end() };
        let (expression, read) = cursor.phrase(&mut named)?;
        if !cursor.rest.is_empty() {
            return Err(anyhow!("left over in « {line} »: {}", cursor.rest));
        }
        entries.push(format!("{key}: {expression}"));
        readings.push(Reading { key: key.to_string(), phrase: phrase.trim_end().to_string(), records: read });
    }
    if entries.is_empty() {
        bail!("a plan without a field of the answer");
    }
    Ok((Plan { consultes: named, filtre: Some(format!("{{{}}}", entries.join(", "))) }, readings))
}

/// How one field of the answer was worked out, to show beside it: the
/// phrase as the model wrote it, and a jq filter that gives the records it
/// was worked out from. A count where a sum was meant, or a name that
/// matched nothing, is then seen and not only trusted.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub key: String,
    pub phrase: String,
    pub records: String,
}

/// One field of an answer as a person is shown it: how it was read, the
/// records it came from, and what it would be read another way.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub key: String,
    pub value: Value,
    pub how: String,
    pub records: Vec<Value>,
    pub otherwise: Vec<Otherwise>,
}

/// Another reading of a number, already worked out: choosing it needs no model.
#[derive(Clone, Debug, PartialEq)]
pub struct Otherwise {
    pub how: String,
    pub value: Value,
    pub plan: String,
}

/// How sure the model was of the whole plan, as a person is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trust {
    Sure,
    /// Answered, with how it was read and the other readings in view.
    Check,
    /// Too unsure to answer: saying so is better than a wrong number.
    Unsure,
}

impl Trust {
    /// From how likely the model held its whole plan. Measured on 280
    /// questions it had never seen: see the spike's notes for the split.
    pub fn of(held: f32) -> Trust {
        match held {
            h if h >= 0.5 => Trust::Sure,
            h if h >= 0.1 => Trust::Check,
            _ => Trust::Unsure,
        }
    }
}

/// A phrase of a plan as a sentence: « suma import de despeses on categoria
/// és "sopars" » is « La suma de import de despeses on categoria és "sopars" ».
pub fn said(phrase: &str) -> String {
    let (first, rest) = phrase.split_once(' ').unwrap_or((phrase, ""));
    match first {
        "compta" if rest.contains(" diferents de ") => format!("Quants {rest}"),
        "compta" => format!("Quants registres hi ha de {rest}"),
        "suma" => format!("La suma de {rest}"),
        "mitjana" => format!("La mitjana de {rest}"),
        "llista" => format!("La llista de {rest}"),
        "hi" => format!("Si {phrase}"),
        _ => format!("El camp {phrase}"),
    }
}

/// What a person is shown for the plan the model wrote, over the records
/// of the queries it read (`run` gives them, or refuses).
pub fn shown(text: &str, ask: &PlanAsk, mut run: impl FnMut(&str) -> Option<Value>) -> Result<Vec<Shown>> {
    let (plan, readings) = read(text)?;
    let crate::Filled::Answer(answer) = plan.answer(&ask.schema, &mut run) else {
        return Ok(Vec::new());
    };
    let lines: Vec<&str> = text.trim().lines().collect();
    let mut out = Vec::new();
    for reading in readings {
        let value = answer.get(&reading.key).cloned().unwrap_or(Value::Null);
        let from = Plan { consultes: plan.consultes.clone(), filtre: Some(format!("{{records: {}}}", reading.records)) };
        let records = match from.answer(&serde_json::json!({"properties": {"records": {"type": "array"}}}), &mut run) {
            crate::Filled::Answer(found) => found["records"].as_array().cloned().unwrap_or_default(),
            crate::Filled::NotEnoughData => Vec::new(),
        };
        let mut otherwise = Vec::new();
        for other in alternatives(&reading.phrase, ask) {
            let changed: Vec<String> = lines
                .iter()
                .map(|line| match line.split_once(": ") {
                    Some((key, _)) if key == reading.key => format!("{key}: {other}"),
                    _ => line.to_string(),
                })
                .collect();
            let changed = changed.join("\n");
            let Ok(plan) = compile(&changed) else { continue };
            if let crate::Filled::Answer(answer) = plan.answer(&ask.schema, &mut run) {
                let other_value = answer.get(&reading.key).cloned().unwrap_or(Value::Null);
                if other_value != value {
                    otherwise.push(Otherwise { how: said(&other), value: other_value, plan: changed });
                }
            }
        }
        out.push(Shown { key: reading.key, value, how: said(&reading.phrase), records, otherwise });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ask() -> PlanAsk {
        PlanAsk {
            date: "2026-11-18".into(),
            instruction: "Quant he gastat en sopars?".into(),
            schema: json!({"type": "object", "properties": {"total": {"type": "number"}, "ultim": {"type": "string"}}}),
            queries: vec![Offered {
                name: "despeses".into(),
                tool: "Despeses".into(),
                description: "Les despeses.".into(),
                records: vec![
                    json!({"data": "2026-11-02", "categoria": "Sopars", "import": 30.5, "pagat": true, "amb": ["Èlia"]}),
                    json!({"data": "2026-11-09", "categoria": "Sopars", "import": 20, "pagat": false, "amb": []}),
                    json!({"data": "2026-11-10", "categoria": "Llibres", "import": 12, "pagat": true, "amb": []}),
                ],
            }],
        }
    }

    fn answer(words: &str) -> Filled {
        let ask = ask();
        let schema = json!({"type": "object", "properties": {"x": {}}});
        compile(words).unwrap().answer(&schema, |name| ask.queries.iter().find(|q| q.name == name).map(|q| Value::Array(q.records.clone())))
    }

    use crate::Filled;

    #[test]
    fn each_phrase_gives_what_it_says() {
        let given = |words: &str| match answer(&format!("llegeix despeses\nx: {words}")) {
            Filled::Answer(answer) => answer["x"].clone(),
            Filled::NotEnoughData => Value::Null,
        };
        assert_eq!(given("suma import de despeses on categoria és \"Sopars\""), json!(50.5));
        assert_eq!(given("compta despeses on categoria és \"sopars\" i no pagat"), json!(1));
        assert_eq!(given("mitjana import de despeses on data des de \"2026-11-09\" fins a \"2026-11-10\""), json!(16.0));
        assert_eq!(given("llista sense repetir categoria de despeses"), json!(["Llibres", "Sopars"]));
        assert_eq!(given("data de despeses amb import més gran on pagat"), json!("2026-11-02"));
        assert_eq!(given("categoria del primer de despeses on import més petit que 15"), json!("Llibres"));
        assert_eq!(given("compta categoria diferents de despeses on pagat"), json!(2));
        assert_eq!(given("hi ha despeses on amb inclou \"èlia\""), json!(true));
        assert_eq!(given("import del primer de despeses on categoria conté \"cine\""), Value::Null);
        assert_eq!(given("mitjana import de despeses on categoria és \"cine\""), Value::Null);
    }

    #[test]
    fn a_reading_gives_the_records_a_field_came_from() {
        let (_, readings) = read("llegeix despeses\nx: suma import de despeses on categoria és \"sopars\" i pagat").unwrap();
        assert_eq!(readings[0].phrase, "suma import de despeses on categoria és \"sopars\" i pagat");
        assert_eq!(readings[0].records, "[.despeses[] | select((.categoria | ascii_downcase) == \"sopars\" and .pagat)]");
    }

    #[test]
    fn a_number_could_have_been_a_count_a_sum_or_an_average() {
        assert_eq!(alternatives("compta despeses on pagat", &ask()), ["suma import de despeses on pagat", "mitjana import de despeses on pagat"]);
        assert_eq!(alternatives("suma import de despeses", &ask()), ["compta despeses", "mitjana import de despeses"]);
        assert!(alternatives("llista categoria de despeses", &ask()).is_empty());
    }

    #[test]
    fn the_grammar_names_every_field_of_the_answer() {
        let grammar = plan_grammar(&ask(), &["despeses".to_string()]);
        assert!(grammar.starts_with("root ::= \"llegeix despeses\\n\" \"total: \" number-of \"\\n\" \"ultim: \" text-of\n"), "{grammar}");
        assert_eq!(compile("res").unwrap().filtre, None);
    }
}
