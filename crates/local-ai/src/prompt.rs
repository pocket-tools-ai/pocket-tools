//! The conversation the filler model reads, in FunctionGemma's own format.
//! The developer turn declares the queries of the tools the router chose,
//! `respon`, whose parameters are the schema to fill, and `falten_dades`.
//! The model calls queries one at a time and reads what each returns; it
//! ends with `respon` or `falten_dades`.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::calculator::Calculator;

pub(crate) const END_CALL: &str = "<end_function_call>";
pub(crate) const ANSWER: &str = "respon";
pub(crate) const NOT_ENOUGH: &str = "falten_dades";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ask {
    /// Said as people say it, "dilluns 21 de desembre de 2026": the model
    /// has no clock, and most instructions are about days.
    pub today: String,
    /// Today as YYYY-MM-DD, for the operations that look at dates.
    #[serde(default)]
    pub date: String,
    pub instruction: String,
    pub schema: Value,
    pub queries: Vec<Query>,
    /// Questions like this one that the tools bring answered, for the
    /// model to adapt. Only Gemma 4's prompt shows them: the small models
    /// were trained without.
    #[serde(default)]
    pub examples: Vec<WorkedExample>,
}

/// A question a tool's maker expects, and the jq filter that answers it
/// over what `query` returns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedExample {
    pub query: String,
    pub question: String,
    pub filter: String,
}

/// A query a tool offers other tools, as its `queries/<name>.js` declares
/// it. The description is also what the person reads before allowing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub name: String,
    pub description: String,
    /// The tool that offers it, which the model reads with the description:
    /// a question names a tool more often than what its data holds.
    #[serde(default)]
    pub tool: String,
}

/// A query the model called, and what it returned.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Called {
    pub name: String,
    pub result: Value,
    /// An operation's arguments; a query takes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Value>,
}

/// The chat format the model was trained on, which the prompt is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Gemma's developer turn with `declaration:` and `call:name{…}`.
    FunctionGemma,
    /// Qwen's `<tools>` JSON and `<tool_call>` blocks.
    Qwen,
    /// Liquid's LFM2: a JSON list of tools, calls written `name(…)`.
    Lfm,
    /// Gemma 4's: FunctionGemma's with other marks. The model is used as it
    /// comes, so its prompt also says how to go about an ask.
    Gemma4,
}

const ANSWER_DESCRIPTION: &str = "Respon a la instrucció amb les dades que han tornat les funcions. Fes servir només aquestes dades.";
const NOT_ENOUGH_DESCRIPTION: &str = "Les funcions no tenen prou dades per respondre.";

impl Format {
    pub fn named(name: &str) -> Option<Format> {
        match name {
            "functiongemma" => Some(Format::FunctionGemma),
            "qwen" => Some(Format::Qwen),
            "lfm" => Some(Format::Lfm),
            "gemma4" => Some(Format::Gemma4),
            _ => None,
        }
    }

    pub(crate) fn of_architecture(architecture: &str) -> Format {
        if architecture.starts_with("qwen") {
            Format::Qwen
        } else if architecture.starts_with("lfm") {
            Format::Lfm
        } else if architecture.starts_with("gemma4") {
            Format::Gemma4
        } else {
            Format::FunctionGemma
        }
    }

    fn declaration(self, name: &str, description: &str, parameters: Option<&Value>) -> String {
        match self {
            Format::FunctionGemma => declaration(name, description, parameters),
            Format::Gemma4 => in_gemma4_marks(&declaration(name, description, parameters)),
            Format::Qwen => {
                let parameters = parameters.cloned().unwrap_or_else(|| serde_json::json!({ "type": "object", "properties": {} }));
                let function = serde_json::json!({ "type": "function", "function": { "name": name, "description": description, "parameters": parameters } });
                format!("{function}\n")
            }
            Format::Lfm => {
                let parameters = parameters.cloned().unwrap_or_else(|| serde_json::json!({ "type": "object", "properties": {} }));
                let tool = serde_json::json!({ "name": name, "description": description, "parameters": parameters });
                format!("{tool}, ")
            }
        }
    }

    /// Where the model starts writing a call: the function's name comes next.
    pub(crate) fn call_start(self) -> &'static str {
        match self {
            Format::FunctionGemma => "<start_function_call>call:",
            Format::Qwen => "<tool_call>\n{\"name\": \"",
            Format::Lfm => "<|tool_call_start|>[",
            Format::Gemma4 => "<|tool_call>call:",
        }
    }

    /// A call as the model writes it, from its name on, up to the next
    /// control token: the tokenizer joins a call's last brace with the
    /// plain text after it, so a grammar that stopped at the brace would
    /// keep the model from writing the token it learned.
    pub fn call(self, name: &str, arguments: &str) -> String {
        match self {
            Format::FunctionGemma | Format::Gemma4 => format!("{name}{arguments}"),
            Format::Qwen => format!("{name}\", \"arguments\": {arguments}}}\n"),
            Format::Lfm if arguments == "{}" => format!("{name}()]"),
            Format::Lfm => format!("{name}({arguments})]"),
        }
    }

    /// What closes a call once the grammar is done with it.
    pub fn end_call(self) -> &'static str {
        match self {
            Format::FunctionGemma => END_CALL,
            Format::Qwen => "</tool_call><|im_end|>\n",
            Format::Lfm => "<|tool_call_end|><|im_end|>\n",
            Format::Gemma4 => "<tool_call|>",
        }
    }

    /// What follows a call the model made: its result, and the start of the
    /// model's next call.
    pub fn response(self, call: &Called) -> String {
        match self {
            Format::FunctionGemma => format!(
                "<start_function_response>response:{name}{{value:<escape>{result}<escape>}}<end_function_response>{start}",
                name = call.name,
                result = call.result,
                start = self.call_start(),
            ),
            Format::Qwen => format!(
                "<|im_start|>user\n<tool_response>\n{result}\n</tool_response><|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n{start}",
                result = call.result,
                start = self.call_start(),
            ),
            Format::Gemma4 => format!(
                "<|tool_response>response:{name}{{value:<|\"|>{result}<|\"|>}}<tool_response|>{start}",
                name = call.name,
                result = call.result,
                start = self.call_start(),
            ),
            Format::Lfm => format!(
                "<|im_start|>tool\n{result}<|im_end|>\n<|im_start|>assistant\n{start}",
                result = call.result,
                start = self.call_start(),
            ),
        }
    }

    /// A grammar alternative: the function's name, and its arguments as
    /// `rule`, or `{}` without one.
    pub(crate) fn alternative(self, name: &str, rule: Option<&str>, quote: impl Fn(&str) -> String) -> String {
        match (self, rule) {
            (Format::FunctionGemma | Format::Gemma4, None) => quote(&format!("{name}{{}}")),
            (Format::FunctionGemma | Format::Gemma4, Some(rule)) => format!("{} {rule}", quote(name)),
            (Format::Qwen, None) => quote(&format!("{name}\", \"arguments\": {{}}}}\n")),
            (Format::Qwen, Some(rule)) => format!("{} {rule} {}", quote(&format!("{name}\", \"arguments\": ")), quote("}\n")),
            (Format::Lfm, None) => quote(&format!("{name}()]")),
            (Format::Lfm, Some(rule)) => format!("{} {rule} {}", quote(&format!("{name}(")), quote(")]")),
        }
    }

    /// What the model wrote as `name{args}`, whatever the format.
    pub(crate) fn plain(self, text: &str) -> String {
        match self {
            Format::FunctionGemma | Format::Gemma4 => text.to_string(),
            Format::Qwen => match text.split_once("\", \"arguments\": ") {
                Some((name, args)) => format!("{name}{}", args.strip_suffix('}').unwrap_or(args)),
                None => text.to_string(),
            },
            Format::Lfm => {
                let inner = text.strip_suffix(']').unwrap_or(text);
                let inner = inner.strip_suffix(')').unwrap_or(inner);
                match inner.split_once('(') {
                    Some((name, "")) => format!("{name}{{}}"),
                    Some((name, args)) => format!("{name}{args}"),
                    None => text.to_string(),
                }
            }
        }
    }
}

impl Ask {
    /// Everything up to where the model writes its next call's name. It
    /// starts with `fixed(format, calculator)`, the same for every ask,
    /// which the filler reads once and keeps.
    pub fn conversation(&self, format: Format, calculator: Calculator, called: &[Called]) -> String {
        let mut out = fixed(format, calculator);
        for query in &self.queries {
            let description = match query.tool.as_str() {
                "" => query.description.clone(),
                tool => format!("{tool}: {}", query.description),
            };
            out.push_str(&format.declaration(&query.name, &description, None));
        }
        out.push_str(&format.declaration(ANSWER, ANSWER_DESCRIPTION, Some(&self.schema)));
        if format == Format::Lfm {
            // The answer is the list's last tool.
            out.truncate(out.trim_end_matches(", ").len());
        }
        let (today, instruction) = (&self.today, self.instruction.trim());
        out.push_str(&match format {
            Format::FunctionGemma => format!("<end_of_turn>\n<start_of_turn>user\nAvui és {today}. {instruction}<end_of_turn>\n<start_of_turn>model\n"),
            Format::Qwen => format!("</tools>\n\nFor each function call, return a json object with function name and arguments within <tool_call></tool_call> XML tags:\n<tool_call>\n{{\"name\": <function-name>, \"arguments\": <args-json-object>}}\n</tool_call><|im_end|>\n<|im_start|>user\nAvui és {today}. {instruction}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"),
            Format::Gemma4 => format!("<turn|>\n<|turn>user\n{}Avui és {today}. {instruction}<turn|>\n<|turn>model\n", shown(&self.examples)),
            Format::Lfm => format!("]<|im_end|>\n<|im_start|>user\nAvui és {today}. {instruction}<|im_end|>\n<|im_start|>assistant\n"),
        });
        out.push_str(format.call_start());
        for call in called {
            out.push_str(&format.call(&call.name, &arguments(call)));
            out.push_str(format.end_call());
            out.push_str(&format.response(call));
        }
        out
    }
}

/// How every conversation starts in this format with this calculator: what
/// doesn't depend on the ask.
pub fn fixed(format: Format, calculator: Calculator) -> String {
    match format {
        Format::FunctionGemma => format!(
            "<bos><start_of_turn>developer\nYou are a model that can do function calling with the following functions{}{}",
            calculator.declarations(),
            declaration(NOT_ENOUGH, NOT_ENOUGH_DESCRIPTION, None),
        ),
        Format::Gemma4 => format!(
            "<bos><|turn>system\n{HOW_TO_ANSWER}{}{}{}",
            if calculator == Calculator::Jq { JQ_BY_EXAMPLE } else { "" },
            in_gemma4_marks(&calculator.declarations()),
            in_gemma4_marks(&declaration(NOT_ENOUGH, NOT_ENOUGH_DESCRIPTION, None)),
        ),
        Format::Qwen => {
            let mut out = String::from("<|im_start|>system\n# Tools\n\nYou may call one or more functions to assist with the user query.\n\nYou are provided with function signatures within <tools></tools> XML tags:\n<tools>\n");
            for (name, description, parameters) in calculator.json_declarations() {
                out.push_str(&format.declaration(name, description, Some(&parameters)));
            }
            out.push_str(&format.declaration(NOT_ENOUGH, NOT_ENOUGH_DESCRIPTION, None));
            out
        }
        Format::Lfm => {
            let mut out = String::from("<|startoftext|><|im_start|>system\nList of tools: [");
            for (name, description, parameters) in calculator.json_declarations() {
                out.push_str(&format.declaration(name, description, Some(&parameters)));
            }
            out.push_str(&format.declaration(NOT_ENOUGH, NOT_ENOUGH_DESCRIPTION, None));
            out
        }
    }
}

/// What fine-tuning teaches the small models by example.
const HOW_TO_ANSWER: &str = "Respons preguntes sobre les dades d'altres eines cridant funcions, una cada vegada. Primer crida la consulta que té les dades (no porta arguments i torna una llista de registres). Després, si cal buscar, filtrar, comptar, sumar o ordenar, no ho facis mai de memòria: fes servir les funcions de càlcul sobre aquella consulta, amb els noms de camp i els valors tal com surten als registres. Pots cridar més d'una consulta i fer més d'un càlcul. Quan tinguis el resultat, crida respon: només el valor, copiat tal com surt a les dades, sense cap frase, i les dates com a AAAA-MM-DD. Si cap consulta té la informació, crida falten_dades.";

/// The mistake a model that knows some jq makes is to calculate after `.[]`,
/// on each record, instead of on the list.
const JQ_BY_EXAMPLE: &str = "\n\nEl filtre jq rep la llista sencera de registres. Exemples:\n- buscar: [.[] | select(.nom == \"X\")]\n- un text que conté una paraula: [.[] | select(.text | ascii_downcase | contains(\"x\"))]\n- comptar: [.[] | select(.nom == \"X\")] | length\n- sumar: [.[] | select(.nom == \"X\") | .preu] | add\n- llistar un camp: [.[] | select(.nom == \"X\") | .lloc]\n- entre dues dates: [.[] | select(.data >= \"2020-01-01\" and .data <= \"2020-01-07\")]\n- el més gran: max_by(.preu)\n- l'últim fins avui: [.[] | select(.data <= \"2020-01-01\")] | max_by(.data)\n- el proper: [.[] | select(.data >= \"2020-01-01\")] | min_by(.data)";

fn shown(examples: &[WorkedExample]) -> String {
    if examples.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = examples
        .iter()
        .map(|e| format!("- «{}» → consulta {}, filtre jq: {}\n", e.question, e.query, e.filter))
        .collect();
    format!(
        "Exemples ja resolts de preguntes semblants. Si n'hi ha cap que s'hi assembli, adapta'n el filtre als valors d'aquesta pregunta:\n{}\n",
        lines.concat()
    )
}

fn in_gemma4_marks(functiongemma: &str) -> String {
    functiongemma
        .replace("<start_function_declaration>", "<|tool>")
        .replace("<end_function_declaration>", "<tool|>")
        .replace("description:<escape><escape>,", "")
        .replace("<escape>", "<|\"|>")
}

/// How the model writes a call's arguments: compact JSON, none for a
/// query.
pub fn arguments(call: &Called) -> String {
    match &call.args {
        Some(args) => args.to_string(),
        None => "{}".to_string(),
    }
}

fn declaration(name: &str, description: &str, parameters: Option<&Value>) -> String {
    let parameters = match parameters {
        Some(schema) => format!(",parameters:{}", object_declaration(schema)),
        None => String::new(),
    };
    format!(
        "<start_function_declaration>declaration:{name}{{description:<escape>{description}<escape>{parameters}}}<end_function_declaration>"
    )
}

fn object_declaration(schema: &Value) -> String {
    let mut out = String::from("{");
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        out.push_str("properties:{");
        out.push_str(&properties_declaration(properties));
        out.push_str("},");
    }
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        out.push_str(&format!("required:[{}],", escaped_list(required)));
    }
    out.push_str("type:<escape>OBJECT<escape>}");
    out
}

fn properties_declaration(properties: &serde_json::Map<String, Value>) -> String {
    let mut fields = Vec::new();
    for (key, value) in properties {
        let description = value
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let kind = type_name(value);
        let mut field = format!("{key}:{{description:<escape>{description}<escape>");
        if let Some(options) = value.get("enum").and_then(Value::as_array) {
            field.push_str(&format!(",enum:[{}]", escaped_list(options)));
        }
        if kind == "OBJECT" {
            if let Some(inner) = value.get("properties").and_then(Value::as_object) {
                field.push_str(&format!(
                    ",properties:{{{}}}",
                    properties_declaration(inner)
                ));
            }
        }
        if kind == "ARRAY" {
            if let Some(items) = value.get("items") {
                let item_kind = type_name(items);
                match items.get("properties").and_then(Value::as_object) {
                    Some(inner) => field.push_str(&format!(
                        ",items:{{properties:{{{}}},type:<escape>{item_kind}<escape>}}",
                        properties_declaration(inner)
                    )),
                    None => field.push_str(&format!(",items:{{type:<escape>{item_kind}<escape>}}")),
                }
            }
        }
        field.push_str(&format!(",type:<escape>{kind}<escape>}}"));
        fields.push(field);
    }
    fields.join(",")
}

fn type_name(schema: &Value) -> String {
    let kind = match schema.get("type") {
        Some(Value::String(kind)) => kind.as_str(),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null")
            .unwrap_or("string"),
        _ => "string",
    };
    kind.to_uppercase()
}

fn escaped_list(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => format!("<escape>{text}<escape>"),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Which library holds the model to its grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrammarEngine {
    /// llama.cpp's own GBNF, from JSON schemas by its converter.
    Gbnf,
    /// llguidance, from a Lark grammar with the schemas inline.
    Llguidance,
}

/// What the model may write next: a query it hasn't called yet, a
/// calculation on what the queries returned, `respon` with JSON that fits
/// the schema, or `falten_dades{}`.
pub(crate) struct Choices<'a> {
    pub format: Format,
    pub answer: &'a Value,
    pub queries: Vec<&'a str>,
    pub calculations: Vec<(&'static str, Value)>,
}

impl Choices<'_> {
    pub(crate) fn gbnf(&self) -> Result<String> {
        let quote = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
        let mut alternatives = vec![self.format.alternative(NOT_ENOUGH, None, quote)];
        alternatives.extend(self.queries.iter().map(|name| self.format.alternative(name, None, quote)));
        let mut rules = String::new();
        let mut named = vec![(ANSWER, self.answer.clone())];
        named.extend(self.calculations.iter().cloned());
        for (i, (name, schema)) in named.iter().enumerate() {
            let json = llama_cpp_2::json_schema_to_grammar(&schema.to_string())
                .with_context(|| format!("{name}'s schema can't become a grammar"))?;
            let prefix = format!("g{i}-");
            rules.push_str(&prefixed(&json, &prefix));
            alternatives.push(self.format.alternative(name, Some(&format!("{prefix}root")), quote));
        }
        Ok(format!("root ::= {}\n{rules}", alternatives.join(" | ")))
    }

    pub(crate) fn lark(&self) -> String {
        let compact = |schema: &Value| {
            let mut schema = schema.clone();
            if let Some(object) = schema.as_object_mut() {
                object.insert("x-guidance".into(), serde_json::json!({ "whitespace_flexible": false }));
            }
            schema
        };
        let literal = |text: &str| Value::String(text.to_string()).to_string();
        let mut alternatives = vec![self.format.alternative(NOT_ENOUGH, None, literal)];
        alternatives.extend(self.queries.iter().map(|name| self.format.alternative(name, None, literal)));
        let mut rules = String::new();
        let mut named = vec![(ANSWER, self.answer.clone())];
        named.extend(self.calculations.iter().cloned());
        for (i, (name, schema)) in named.iter().enumerate() {
            rules.push_str(&format!("args{i}: %json {}\n", compact(schema)));
            alternatives.push(self.format.alternative(name, Some(&format!("args{i}")), literal));
        }
        format!("start: {}\n{rules}", alternatives.join(" | "))
    }
}

/// `gbnf`'s rules renamed with `prefix`, so several schemas' grammars can
/// stand side by side: every rule they define, wherever it is named outside
/// a literal or a character class.
fn prefixed(gbnf: &str, prefix: &str) -> String {
    let defined: Vec<&str> = gbnf.lines().filter_map(|line| line.split_once(" ::=").map(|(name, _)| name.trim())).collect();
    let mut out = String::new();
    for line in gbnf.lines() {
        let mut chars = line.chars().peekable();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if defined.contains(&word.as_str()) {
                out.push_str(prefix);
            }
            out.push_str(word);
            word.clear();
        };
        while let Some(c) = chars.next() {
            match c {
                '"' | '[' => {
                    flush(&mut word, &mut out);
                    let close = if c == '"' { '"' } else { ']' };
                    out.push(c);
                    while let Some(inner) = chars.next() {
                        out.push(inner);
                        if inner == '\\' {
                            if let Some(escaped) = chars.next() {
                                out.push(escaped);
                            }
                        } else if inner == close {
                            break;
                        }
                    }
                }
                c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => word.push(c),
                c => {
                    flush(&mut word, &mut out);
                    out.push(c);
                }
            }
        }
        flush(&mut word, &mut out);
        out.push('\n');
    }
    out
}

/// What the model wrote as one call.
pub(crate) enum Step {
    Query(String),
    Calculation(String, Value),
    Done(crate::Filled),
}

pub(crate) fn read_step(format: Format, text: &str, calculator: Calculator) -> Result<Step> {
    let text = format.plain(text.trim().trim_end_matches(END_CALL));
    let text = text.as_str();
    if text.starts_with(NOT_ENOUGH) {
        return Ok(Step::Done(crate::Filled::NotEnoughData));
    }
    if let Some(json) = text.strip_prefix(ANSWER) {
        let value = serde_json::from_str(json).with_context(|| format!("not JSON: {json}"))?;
        return Ok(Step::Done(crate::Filled::Answer(value)));
    }
    if let Some((name, json)) = text.split_once('{') {
        if calculator.names().contains(&name) && json != "}" {
            let args = serde_json::from_str(&format!("{{{json}")).with_context(|| format!("not JSON: {json}"))?;
            return Ok(Step::Calculation(name.to_string(), args));
        }
    }
    match text.strip_suffix("{}") {
        Some(name) if !name.is_empty() => Ok(Step::Query(name.to_string())),
        _ => bail!("the model wrote no call: {text}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_of_two_grammars_are_kept_apart_but_literals_are_left_alone() {
        let gbnf = "root ::= \"{\" space x-kv \"}\" space\nspace ::= | \" \"\nx-kv ::= \"\\\"space\\\"\" [a-z] space\n";
        assert_eq!(
            prefixed(gbnf, "g1-"),
            "g1-root ::= \"{\" g1-space g1-x-kv \"}\" g1-space\ng1-space ::= | \" \"\ng1-x-kv ::= \"\\\"space\\\"\" [a-z] g1-space\n"
        );
    }
}
