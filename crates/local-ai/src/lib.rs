//! A small AI engine that runs on the device: an embedding model to compare
//! texts, and a small generative model that fills a JSON schema from what
//! other tools' read functions return. Nothing here knows about Tauri or
//! about tools: `tool-node` and the app give it texts and read results.

use std::{num::NonZeroU32, path::Path, sync::OnceLock};

use anyhow::{Context, Result, anyhow, bail};
use llama_cpp_2::{
    context::{
        LlamaContext,
        params::LlamaContextParams,
        session::{LlamaStateSeqFlags, SeqState},
    },
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
    token::{LlamaToken, data::LlamaTokenData, data_array::LlamaTokenDataArray},
};
use serde_json::Value;

mod calculator;
mod engine;
mod operations;
mod plan;
mod prompt;
pub mod bind;
pub mod words;

pub use engine::{Asked, Engine, InstalledTool, Permissions};

pub use calculator::{Calculator, Computation};
pub use operations::Operation;
pub use plan::{Offered, Plan, PlanAsk, Planning, chat, tools as tools_of, turn_end, values_of};
pub use prompt::GrammarEngine;
pub use prompt::{Ask, Called, Format, Query, WorkedExample, arguments};

// llama.cpp refuses a second initialisation, and every model shares it.
fn backend() -> &'static LlamaBackend {
    static BACKEND: OnceLock<LlamaBackend> = OnceLock::new();
    BACKEND.get_or_init(|| {
        let mut backend = LlamaBackend::init().expect("llama.cpp initialises once");
        if std::env::var_os("LOCAL_AI_LOGS").is_none() {
            backend.void_logs();
        }
        backend
    })
}

fn load(path: &Path) -> Result<LlamaModel> {
    LlamaModel::load_from_file(backend(), path, &LlamaModelParams::default())
        .with_context(|| format!("loading {}", path.display()))
}

/// What a text is for: the instruction that searches, or what is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Query,
    Passage,
}

/// Each embedding model was trained with its own prefixes, and is worse
/// without them.
#[derive(Clone, Copy, Debug)]
enum Prefixes {
    E5,
    EmbeddingGemma,
    None,
}

impl Prefixes {
    fn of(model: &LlamaModel) -> Prefixes {
        let architecture = model
            .meta_val_str("general.architecture")
            .unwrap_or_default();
        let name = model
            .meta_val_str("general.name")
            .unwrap_or_default()
            .to_lowercase();
        if architecture.starts_with("gemma") {
            Prefixes::EmbeddingGemma
        } else if architecture == "bert" || name.contains("e5") {
            Prefixes::E5
        } else {
            Prefixes::None
        }
    }

    fn apply(self, side: Side, text: &str) -> String {
        match (self, side) {
            (Prefixes::E5, Side::Query) => format!("query: {text}"),
            (Prefixes::E5, Side::Passage) => format!("passage: {text}"),
            (Prefixes::EmbeddingGemma, Side::Query) => {
                format!("task: search result | query: {text}")
            }
            (Prefixes::EmbeddingGemma, Side::Passage) => format!("title: none | text: {text}"),
            (Prefixes::None, _) => text.to_string(),
        }
    }
}

pub struct Embedder {
    model: LlamaModel,
    prefixes: Prefixes,
    threads: i32,
}

impl Embedder {
    pub fn load(path: &Path, threads: i32) -> Result<Embedder> {
        let model = load(path)?;
        let prefixes = Prefixes::of(&model);
        Ok(Embedder {
            model,
            prefixes,
            threads,
        })
    }

    /// One unit-length vector per text, so a dot product is their cosine.
    pub fn embed(&self, side: Side, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let n_ctx = self.model.n_ctx_train().min(2048);
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx))
            .with_n_batch(n_ctx)
            .with_n_ubatch(n_ctx)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads)
            .with_embeddings(true);
        let mut ctx = self.model.new_context(backend(), params)?;
        let mut vectors = Vec::with_capacity(texts.len());
        for text in texts {
            let text = self.prefixes.apply(side, text);
            let mut tokens = self.model.vocab().tokenize(text.as_bytes(), true, false);
            tokens.truncate(n_ctx as usize);
            let mut batch = LlamaBatch::new(tokens.len(), 1);
            batch.add_sequence(&tokens, 0, false)?;
            ctx.clear_kv_cache();
            ctx.decode(&mut batch)?;
            vectors.push(unit(ctx.embeddings_seq_ith(0)?));
        }
        Ok(vectors)
    }
}

fn unit(vector: &[f32]) -> Vec<f32> {
    let length = vector
        .iter()
        .map(|x| x * x)
        .sum::<f32>()
        .sqrt()
        .max(f32::EPSILON);
    vector.iter().map(|x| x / length).collect()
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The positions of the `k` vectors of `among` closest to `to`, closest
/// first.
pub fn nearest(to: &[f32], among: &[Vec<f32>], k: usize) -> Vec<usize> {
    let mut ranked: Vec<(usize, f32)> = among
        .iter()
        .enumerate()
        .map(|(i, vector)| (i, cosine(to, vector)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked.into_iter().take(k).map(|(i, _)| i).collect()
}

/// What `ask` gives a tool: the schema filled, or that the tools it could
/// read don't hold enough to fill it.
#[derive(Clone, Debug, PartialEq)]
pub enum Filled {
    Answer(Value),
    NotEnoughData,
}

pub struct Filler {
    model: LlamaModel,
    threads: i32,
    pub calculator: Calculator,
    pub engine: GrammarEngine,
    pub format: Format,
    // Walking Gemma's 262,144 tokens takes a while: once per model.
    llguidance: OnceLock<llguidance::ParserFactory>,
    fixed: std::sync::Mutex<Option<(Calculator, SeqState, i32)>>,
}

const MAX_CALL_TOKENS: usize = 384;
const MAX_QUERIES: usize = 4;
const MAX_CALCULATIONS: usize = 3;
const CONTEXT: u32 = 4096;

/// What a query gave the engine: its result, or that the person did not
/// allow it, which the model reads as an error and answers without.
pub enum Ran {
    Result(Value),
    Refused,
}

/// How long `ask` took, in its steps.
#[derive(Clone, Debug, Default)]
pub struct Timings {
    pub prompt_tokens: usize,
    pub reading: std::time::Duration,
    pub writing: std::time::Duration,
    pub calls: Vec<String>,
    /// Reading the part of the prompt that is the same for every ask, or
    /// putting back what an earlier ask read of it.
    pub fixed: std::time::Duration,
    /// How likely the model held its least likely choice among the first
    /// tokens of a plan.
    pub sure: f32,
    pub steps: Vec<Step>,
    /// Of the plans that voted, how many gave the answer that won.
    pub agreed: (usize, usize),
}

/// One token of a plan: how likely the model held it, and the next likeliest.
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub piece: String,
    pub held: f32,
    pub other: String,
    pub other_held: f32,
}

impl Filler {
    /// Puts the fixed part of the prompt into `ctx`, read once per
    /// calculator and then copied in; gives how many tokens it is.
    fn read_fixed(&self, ctx: &mut LlamaContext) -> Result<i32> {
        let mut kept = self.fixed.lock().unwrap();
        if let Some((calculator, state, length)) = kept.as_ref() {
            if *calculator == self.calculator && std::env::var_os("LOCAL_AI_NO_PREFIX_CACHE").is_none() {
                ctx.state_seq_set(state, 0)?;
                return Ok(*length);
            }
        }
        let tokens = self.model.vocab().tokenize(prompt::fixed(self.format, self.calculator).as_bytes(), false, true);
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (i, token) in tokens.iter().enumerate() {
            batch.add(*token, i as i32, &[0], false)?;
        }
        ctx.decode(&mut batch)?;
        let state = ctx.state_seq_get(0, LlamaStateSeqFlags::default())?;
        *kept = Some((self.calculator, state, tokens.len() as i32));
        Ok(tokens.len() as i32)
    }

    fn sampler(&self, choices: &prompt::Choices) -> Result<LlamaSampler> {
        match self.engine {
            GrammarEngine::Gbnf => LlamaSampler::grammar(&self.model, &choices.gbnf()?, "root")
                .map_err(|error| anyhow!("the grammar is refused: {error:?}")),
            GrammarEngine::Llguidance => {
                let factory = self.llguidance.get_or_init(|| {
                    let env = LlamaSampler::llguidance_tok_env(&self.model);
                    llguidance::ParserFactory::new_simple(&env).expect("llguidance takes the vocabulary")
                });
                let grammar = llguidance::api::TopLevelGrammar::from_lark(choices.lark());
                let parser = factory.create_parser(grammar);
                let matcher = llguidance::Matcher::new(parser);
                if let Some(error) = matcher.get_error() {
                    bail!("llguidance refuses the grammar: {error}");
                }
                Ok(LlamaSampler::from(matcher))
            }
        }
    }

    pub fn load(path: &Path, threads: i32) -> Result<Filler> {
        let model = load(path)?;
        let format = Format::of_architecture(&model.meta_val_str("general.architecture").unwrap_or_default());
        Ok(Filler {
            model,
            format,
            threads,
            calculator: Calculator::Functions,
            engine: GrammarEngine::Gbnf,
            llguidance: OnceLock::new(),
            fixed: std::sync::Mutex::new(None),
        })
    }

    /// The model calls queries of `ask.queries` one by one, `run` asking the
    /// person and running each, and then fills `ask.schema`. A grammar holds
    /// every call to what it may say, so what comes out always parses.
    pub fn ask(&self, ask: &Ask, mut run: impl FnMut(&Query) -> Ran) -> Result<(Filled, Timings)> {
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(CONTEXT)
            .with_n_threads(self.threads)
            .with_n_threads_batch(self.threads);
        let mut ctx = self.model.new_context(backend(), params)?;
        let mut timings = Timings::default();
        let started = std::time::Instant::now();
        let mut position = self.read_fixed(&mut ctx)?;
        timings.fixed = started.elapsed();
        let fixed = prompt::fixed(self.format, self.calculator);
        let whole = ask.conversation(self.format, self.calculator, &[]);
        let mut text = whole[fixed.len()..].to_string();
        // Only the queries' results: what the operations work on.
        let mut called: Vec<Called> = Vec::new();
        let mut calculations = 0;
        loop {
            let started = std::time::Instant::now();
            let tokens = self.model.vocab().tokenize(text.as_bytes(), false, true);
            timings.prompt_tokens += tokens.len();
            if position as usize + tokens.len() + MAX_CALL_TOKENS > CONTEXT as usize {
                bail!("the conversation outgrew {CONTEXT} tokens");
            }
            let mut batch = LlamaBatch::new(tokens.len().max(1), 1);
            let last = tokens.len() - 1;
            for (i, token) in tokens.iter().enumerate() {
                batch.add(*token, position + i as i32, &[0], i == last)?;
            }
            ctx.decode(&mut batch)?;
            position += tokens.len() as i32;
            timings.reading += started.elapsed();

            let started = std::time::Instant::now();
            let callable: Vec<&str> = if called.len() < MAX_QUERIES {
                ask.queries
                    .iter()
                    .map(|q| q.name.as_str())
                    .filter(|q| !called.iter().any(|c| c.name == *q))
                    .collect()
            } else {
                Vec::new()
            };
            let choices = prompt::Choices {
                format: self.format,
                answer: &ask.schema,
                queries: callable,
                calculations: if calculations < MAX_CALCULATIONS { self.calculator.schemas(&called) } else { Vec::new() },
            };
            let mut grammar = self.sampler(&choices)?;
            let mut out = Vec::new();
            let mut index = batch.n_tokens() - 1;
            for _ in 0..MAX_CALL_TOKENS {
                let token = next_token(&ctx, index, Some(&mut grammar));
                grammar.accept(token);
                if self.model.vocab().is_eog(token) {
                    break;
                }
                out.extend(self.model.vocab().token_to_piece(token, true, None));
                batch.clear();
                batch.add(token, position, &[0], true)?;
                position += 1;
                ctx.decode(&mut batch)?;
                index = 0;
            }
            timings.writing += started.elapsed();
            let wrote = String::from_utf8_lossy(&out).into_owned();
            timings.calls.push(wrote.clone());
            match prompt::read_step(self.format, &wrote, self.calculator)? {
                prompt::Step::Done(filled) => return Ok((filled, timings)),
                prompt::Step::Query(name) => {
                    let query =
                        ask.queries.iter().find(|q| q.name == name).ok_or_else(|| {
                            anyhow!("the model called {name}, which isn't offered")
                        })?;
                    let result = match run(query) {
                        Ran::Result(result) => result,
                        Ran::Refused => {
                            serde_json::json!({ "error": "La persona no ha permès aquesta consulta." })
                        }
                    };
                    let call = Called { name, result, args: None };
                    text = format!("{}{}", self.format.end_call(), self.format.response(&call));
                    called.push(call);
                }
                prompt::Step::Calculation(name, args) => {
                    calculations += 1;
                    let result = self.calculator.run(&name, &args, &called, &ask.date);
                    let call = Called { name, result, args: Some(args) };
                    text = format!("{}{}", self.format.end_call(), self.format.response(&call));
                }
            }
        }
    }
}


fn next_token(ctx: &LlamaContext, index: i32, grammar: Option<&mut LlamaSampler>) -> LlamaToken {
    let logits = ctx.get_logits_ith(index);
    let best = argmax(logits);
    let Some(grammar) = grammar else {
        return LlamaToken(best as i32);
    };
    let mut alone = LlamaTokenDataArray::new(
        vec![LlamaTokenData::new(
            LlamaToken(best as i32),
            logits[best],
            0.0,
        )],
        false,
    );
    alone.apply_sampler(grammar);
    if alone.data[0].logit().is_finite() {
        return LlamaToken(best as i32);
    }
    let mut all = ctx.token_data_array_ith(index);
    all.apply_sampler(grammar);
    all.sample_token_greedy()
}

fn argmax(values: &[f32]) -> usize {
    values
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i)
}

impl Timings {
    /// How likely the model held the whole plan it wrote, when its steps
    /// were kept.
    pub fn held(&self) -> f32 {
        self.steps.iter().map(|s| s.held.max(1e-6).ln()).sum::<f32>().exp()
    }
}
