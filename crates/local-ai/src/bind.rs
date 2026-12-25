//! Binding: a tool says what records it needs, in its own words, and the
//! model says which of the queries on the phone holds them and which of
//! its fields is each field asked for. Nothing is computed here: the
//! asking tool's own code does that, over records handed to it with the
//! field names it chose.

use std::num::NonZeroU32;

use anyhow::{Context, Result, anyhow};
use llama_cpp_2::{context::params::LlamaContextParams, llama_batch::LlamaBatch, sampling::LlamaSampler};
use serde::{Deserialize, Serialize};

use crate::{Filler, Format, plan::Offered};

pub const SYSTEM: &str = "Una eina necessita uns registres i els descriu amb les seves paraules. Digues quina consulta els té i, per cada camp que demana, quin camp de la consulta és. Si la consulta no té un camp, escriu -. Si cap consulta té aquests registres, escriu: res";

pub const NO_QUERY: &str = "res";
pub const NO_FIELD: &str = "-";

const MAX_BINDING_TOKENS: usize = 160;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Need {
    pub kind: String,
    pub description: String,
    pub fields: Vec<NeededField>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NeededField {
    pub name: String,
    pub role: String,
    pub description: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BindAsk {
    pub need: Need,
    pub queries: Vec<Offered>,
}

/// Which query holds what is needed, and its field for each needed field,
/// in the need's order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bound {
    pub query: Option<String>,
    pub fields: Vec<(String, Option<String>)>,
}

/// A binding with how likely the model held it: the whole of it, and its
/// choice of query (or of none) alone.
#[derive(Clone, Debug, Serialize)]
pub struct Judged {
    pub bound: Bound,
    pub held: f32,
    pub query_held: f32,
    pub prompt_tokens: usize,
    pub millis: u128,
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

impl BindAsk {
    pub fn prompt(&self, format: Format) -> String {
        let mut user = String::from("Consultes:\n");
        for query in &self.queries {
            user.push_str(&query.said());
        }
        user.push_str(&format!("Necessita: {}: {}\nCamps:", self.need.kind.trim(), self.need.description.trim()));
        for field in &self.need.fields {
            user.push_str(&format!("\n- {} ({}{}): {}", field.name, field.role, if field.optional { ", opcional" } else { "" }, field.description.trim()));
        }
        crate::plan::chat(format, SYSTEM, &user)
    }

    /// Until the query is named: one of those offered, or none.
    fn choosing_grammar(&self) -> String {
        let queries: Vec<String> = self.queries.iter().map(|q| quoted(&q.name)).collect();
        let after = match self.need.fields.first() {
            Some(first) => format!(" {} [^\\x00]*", quoted(&format!("\n{}: ", first.name))),
            None => String::new(),
        };
        format!("root ::= \"consulta \" ({}){after} | {}\n", queries.join(" | "), quoted(NO_QUERY))
    }

    /// The whole binding once the query is known: each needed field, in
    /// order, with one of that query's fields or none.
    fn fields_grammar(&self, query: &Offered) -> String {
        let mut held: Vec<String> = query.field_names().iter().map(|name| quoted(name)).collect();
        held.push(quoted(NO_FIELD));
        let lines: Vec<String> = self.need.fields.iter().map(|field| format!("{} held", quoted(&format!("\n{}: ", field.name)))).collect();
        format!("root ::= {} {}\nheld ::= {}\n", quoted(&format!("consulta {}", query.name)), lines.join(" "), held.join(" | "))
    }

    pub fn written(&self, bound: &Bound) -> String {
        match &bound.query {
            None => NO_QUERY.to_string(),
            Some(query) => {
                let mut out = format!("consulta {query}");
                for (name, held) in &bound.fields {
                    out.push_str(&format!("\n{name}: {}", held.as_deref().unwrap_or(NO_FIELD)));
                }
                out
            }
        }
    }

    pub fn read(&self, text: &str) -> Result<Bound> {
        let text = text.trim();
        if text == NO_QUERY {
            return Ok(Bound { query: None, fields: Vec::new() });
        }
        let mut lines = text.lines();
        let query = lines.next().and_then(|line| line.strip_prefix("consulta ")).context("the first line names the query")?.to_string();
        let mut fields = Vec::new();
        for line in lines {
            let (name, held) = line.rsplit_once(": ").with_context(|| format!("not « field: field »: {line}"))?;
            fields.push((name.to_string(), (held != NO_FIELD).then(|| held.to_string())));
        }
        Ok(Bound { query: Some(query), fields })
    }
}

impl Filler {
    pub fn bind(&self, ask: &BindAsk) -> Result<Judged> {
        let started = std::time::Instant::now();
        let tokens = self.model.vocab().tokenize(ask.prompt(self.format).as_bytes(), false, true);
        let context = ((tokens.len() + MAX_BINDING_TOKENS).div_ceil(128) * 128) as u32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(context))
            .with_n_batch(context)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(crate::backend(), params)?;
        // The last token is read alone, so that what follows it is asked
        // for at the same place as after each token written.
        let (last, before) = tokens.split_last().context("an empty prompt")?;
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (i, token) in before.iter().enumerate() {
            batch.add(*token, i as i32, &[0], false)?;
        }
        if !before.is_empty() {
            ctx.decode(&mut batch)?;
        }
        batch.clear();
        batch.add(*last, before.len() as i32, &[0], true)?;
        ctx.decode(&mut batch)?;

        let sampler = |grammar: String| LlamaSampler::grammar(&self.model, &grammar, "root").map_err(|error| anyhow!("the grammar is refused: {error:?}"));
        let mut grammar = sampler(ask.choosing_grammar())?;
        let mut choosing = true;
        let (mut held, mut query_held) = (1.0f32, 1.0f32);
        let mut written = Vec::new();
        let mut out: Vec<u8> = Vec::new();
        let mut position = tokens.len() as i32;
        for _ in 0..MAX_BINDING_TOKENS {
            let likeliest = crate::plan::likeliest_allowed(&ctx, &mut grammar);
            let token = crate::next_token(&ctx, 0, Some(&mut grammar));
            grammar.accept(token);
            if self.model.vocab().is_eog(token) {
                break;
            }
            let sure = likeliest.iter().find(|(t, _)| *t == token).map_or(1e-6, |(_, p)| *p);
            held *= sure;
            if choosing {
                query_held *= sure;
            }
            written.push(token);
            out.extend(self.model.vocab().token_to_piece(token, true, None));
            if let (true, Some(closed)) = (choosing, out.iter().position(|b| *b == b'\n')) {
                choosing = false;
                let named = String::from_utf8_lossy(&out[..closed]).trim_start_matches("consulta ").to_string();
                if let Some(query) = ask.queries.iter().find(|q| q.name == named) {
                    let mut fields = sampler(ask.fields_grammar(query))?;
                    if written.iter().all(|token| fields.try_accept(*token).is_ok()) {
                        grammar = fields;
                    }
                }
            }
            batch.clear();
            batch.add(token, position, &[0], true)?;
            position += 1;
            ctx.decode(&mut batch)?;
        }
        let text = String::from_utf8_lossy(&out).into_owned();
        let bound = ask.read(&text).with_context(|| format!("not a binding: {text}"))?;
        Ok(Judged { bound, held, query_held, prompt_tokens: tokens.len(), millis: started.elapsed().as_millis() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_binding_reads_back_as_written() {
        let ask = BindAsk {
            need: Need {
                kind: "despesa".into(),
                description: "Un pagament fet.".into(),
                fields: vec![
                    NeededField { name: "import".into(), role: "diners".into(), description: "quant".into(), optional: false },
                    NeededField { name: "tipus".into(), role: "categoria".into(), description: "en què".into(), optional: true },
                ],
            },
            queries: vec![Offered { name: "pagaments".into(), tool: "Comptes".into(), description: "Pagaments fets.".into(), records: vec![json!({"euros": 3.5, "data": "2026-01-02"})] }],
        };
        let bound = Bound { query: Some("pagaments".into()), fields: vec![("import".into(), Some("euros".into())), ("tipus".into(), None)] };
        assert_eq!(ask.written(&bound), "consulta pagaments\nimport: euros\ntipus: -");
        assert_eq!(ask.read(&ask.written(&bound)).unwrap(), bound);
        assert_eq!(ask.read("res").unwrap(), Bound { query: None, fields: Vec::new() });
        assert!(ask.prompt(Format::Qwen).contains("- tipus (categoria, opcional): en què"));
        assert!(ask.fields_grammar(&ask.queries[0]).contains("\"euros\" | \"data\" | \"-\""));
    }
}

impl Filler {
    /// How likely the model holds "sí" over "no" as its answer to a
    /// question that ends asking for one of the two.
    pub fn yes(&self, system: &str, question: &str) -> Result<f32> {
        let tokens = self.model.vocab().tokenize(crate::plan::chat(self.format, system, question).as_bytes(), false, true);
        let context = ((tokens.len() + 8).div_ceil(64) * 64) as u32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(context))
            .with_n_batch(context)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(crate::backend(), params)?;
        // The last token is read alone, so that what follows it is asked
        // for at the same place as after each token written.
        let (last, before) = tokens.split_last().context("an empty prompt")?;
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (i, token) in before.iter().enumerate() {
            batch.add(*token, i as i32, &[0], false)?;
        }
        if !before.is_empty() {
            ctx.decode(&mut batch)?;
        }
        batch.clear();
        batch.add(*last, before.len() as i32, &[0], true)?;
        ctx.decode(&mut batch)?;
        // The first token of each way the model may start either word.
        let logits = ctx.get_logits_ith(0);
        let first = |word: &str| self.model.vocab().tokenize(word.as_bytes(), false, false).first().map(|token| token.0 as usize);
        let best = |words: [&str; 4]| words.iter().filter_map(|word| first(word)).map(|token| logits[token]).fold(f32::MIN, f32::max);
        let (yes, no) = (best(["sí", "Sí", " sí", " Sí"]), best(["no", "No", " no", " No"]));
        let yes = 1.0 / (1.0 + (no - yes).exp());
        Ok(yes)
    }
}

impl Filler {
    /// What the model writes after a prompt, unconstrained, until it ends
    /// its turn.
    pub fn write_freely(&self, prompt: &str, most: usize) -> Result<String> {
        let tokens = self.model.vocab().tokenize(prompt.as_bytes(), false, true);
        let context = ((tokens.len() + most).div_ceil(128) * 128) as u32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(context))
            .with_n_batch(context)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(crate::backend(), params)?;
        let (last, before) = tokens.split_last().context("an empty prompt")?;
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (i, token) in before.iter().enumerate() {
            batch.add(*token, i as i32, &[0], false)?;
        }
        if !before.is_empty() {
            ctx.decode(&mut batch)?;
        }
        batch.clear();
        batch.add(*last, before.len() as i32, &[0], true)?;
        ctx.decode(&mut batch)?;
        let mut out: Vec<u8> = Vec::new();
        let mut position = tokens.len() as i32;
        for _ in 0..most {
            let token = crate::next_token(&ctx, 0, None);
            if self.model.vocab().is_eog(token) {
                break;
            }
            out.extend(self.model.vocab().token_to_piece(token, true, None));
            batch.clear();
            batch.add(token, position, &[0], true)?;
            position += 1;
            ctx.decode(&mut batch)?;
        }
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }
}
