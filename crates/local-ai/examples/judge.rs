//! A small model's yes/no judgements about short texts, as the phone makes
//! them when glue asks: whether two texts name the same one (`refers`),
//! and whether a stored value is about what was asked (`about`).
//!
//! judge render <format>: stdin lines {kind, a, b, label} → training pieces.
//! judge <model.gguf>: stdin lines {kind, a, b} → how likely "sí", a line each.

use std::io::{BufRead, Write};

use anyhow::Result;
use local_ai::{Filler, Format};
use serde_json::{Value, json};

const REFERS: &str = "Dues eines han escrit un nom cadascuna a la seva manera. Decideix si parlen de la mateixa persona, lloc o cosa.";
const ABOUT: &str = "Decideixes si un valor guardat en una eina és el que algú demana. És que sí quan és la mateixa cosa dita d'una altra manera, un cas concret del que es demana, o una categoria més àmplia que ho inclou. És que no quan és una altra cosa de la mateixa família (dinar no és sopar) o només hi té relació.";

fn asked(pair: &Value) -> (&'static str, String) {
    let text = |key: &str| pair[key].as_str().unwrap_or_default().trim().to_string();
    match pair["kind"].as_str() {
        Some("refers") => (REFERS, format!("Una eina diu: «{}»\nUna altra diu: «{}»\nSón el mateix? Respon sí o no.", text("a"), text("b"))),
        _ => (ABOUT, format!("Es demana: «{}»\nValor guardat: «{}»\nEl valor guardat és el que es demana? Respon sí o no.", text("a"), text("b"))),
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let first = args.next().expect("render or a model");
    let mut out = std::io::stdout().lock();
    if first == "render" {
        let format = Format::named(&args.next().expect("a format")).expect("a known format");
        for line in std::io::stdin().lock().lines() {
            let pair: Value = serde_json::from_str(&line?)?;
            let (system, question) = asked(&pair);
            let said = if pair["label"] == "yes" { "sí" } else { "no" };
            writeln!(out, "{}", json!({ "pieces": [{ "text": local_ai::chat(format, system, &question), "learn": false }, { "text": format!("{said}{}", local_ai::turn_end(format)), "learn": true }] }))?;
        }
        return Ok(());
    }
    let threads: i32 = std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(8);
    let mut filler = Filler::load(std::path::Path::new(&first), threads)?;
    if let Some(format) = std::env::var("FORMAT").ok().and_then(|f| Format::named(&f)) {
        filler.format = format;
    }
    for line in std::io::stdin().lock().lines() {
        let pair: Value = serde_json::from_str(&line?)?;
        let (system, question) = asked(&pair);
        writeln!(out, "{}", filler.yes(system, &question)?)?;
        out.flush()?;
    }
    Ok(())
}
