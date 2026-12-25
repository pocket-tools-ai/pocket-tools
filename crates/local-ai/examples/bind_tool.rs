//! bind_tool render <format>: stdin lines {ask, bound} → training pieces.
//! bind_tool serve <binder.gguf>: stdin lines {need, queries} → a line each
//! with the binding the model gives and how likely it held it.

use std::io::{BufRead, Write};

use anyhow::Result;
use local_ai::bind::{BindAsk, Bound};
use local_ai::{Filler, Format};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Example {
    ask: BindAsk,
    bound: Bound,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("render or serve");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    if mode == "render" {
        let format = Format::named(&args.next().expect("a format")).expect("a known format");
        for line in stdin.lock().lines() {
            let example: Example = serde_json::from_str(&line?)?;
            let written = format!("{}{}", example.ask.written(&example.bound), local_ai::turn_end(format));
            writeln!(out, "{}", json!({ "pieces": [{ "text": example.ask.prompt(format), "learn": false }, { "text": written, "learn": true }] }))?;
        }
        return Ok(());
    }
    let threads: i32 = std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(8);
    let filler = Filler::load(std::path::Path::new(&args.next().expect("a binder model")), threads)?;
    for line in stdin.lock().lines() {
        let ask: BindAsk = serde_json::from_str(&line?)?;
        match filler.bind(&ask) {
            Ok(judged) => writeln!(out, "{}", serde_json::to_string(&judged)?)?,
            Err(error) => writeln!(out, "{}", json!({ "error": format!("{error:#}") }))?,
        }
        out.flush()?;
    }
    Ok(())
}
