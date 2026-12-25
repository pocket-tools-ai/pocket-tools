//! A small model writing the glue itself, as SQL, from what the phone
//! holds (here it may see the values) and what is asked.
//!
//! sql_tool render <format>: stdin lines {ask, sql} → training pieces.
//! sql_tool write <model.gguf>: stdin lines {ask} → a line each with the
//! SQL the model writes (a JSON string), or "res".

use std::io::{BufRead, Write};

use anyhow::Result;
use local_ai::{Filler, Format, PlanAsk};
use serde::Deserialize;
use serde_json::json;

const SYSTEM: &str = "Respons preguntes sobre les dades d'unes eines escrivint una consulta SQLite. Cada consulta de les eines és una taula amb el seu nom i una columna per camp. La teva consulta ha de tornar una sola fila amb les columnes de la resposta. Per comparar textos tens eq(camp, 'text') (iguals, sense mirar majúscules ni accents), has(camp, 'text') (el conté) i holds(llista, 'text') (la llista el té). Si cap taula té la informació, escriu: res";

#[derive(Deserialize)]
struct Example {
    ask: PlanAsk,
    #[serde(default)]
    sql: Option<String>,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("render or write");
    let mut out = std::io::stdout().lock();
    if mode == "render" {
        let format = Format::named(&args.next().expect("a format")).expect("a known format");
        for line in std::io::stdin().lock().lines() {
            let example: Example = serde_json::from_str(&line?)?;
            let written = format!("{}{}", example.sql.as_deref().unwrap_or("res"), local_ai::turn_end(format));
            writeln!(out, "{}", json!({ "pieces": [{ "text": example.ask.prompt_with(format, SYSTEM), "learn": false }, { "text": written, "learn": true }] }))?;
        }
        return Ok(());
    }
    let threads: i32 = std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(8);
    let filler = Filler::load(std::path::Path::new(&args.next().expect("a model")), threads)?;
    for line in std::io::stdin().lock().lines() {
        let example: Example = serde_json::from_str(&line?)?;
        let written = filler.write_freely(&example.ask.prompt_with(filler.format, SYSTEM), 320).unwrap_or_else(|error| format!("error: {error:#}"));
        writeln!(out, "{}", serde_json::to_string(&written)?)?;
        out.flush()?;
    }
    Ok(())
}
