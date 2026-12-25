//! embed <embedder.gguf>: for each line of stdin {"side": "query"|"passage",
//! "text": …}, a line with its vector.

use std::io::BufRead;

use anyhow::Result;
use local_ai::{Embedder, Side};
use serde_json::Value;

fn main() -> Result<()> {
    let embedder = Embedder::load(std::path::Path::new(&std::env::args().nth(1).expect("an embedder")), 4)?;
    for line in std::io::stdin().lock().lines() {
        let asked: Value = serde_json::from_str(&line?)?;
        let side = if asked["side"] == "query" { Side::Query } else { Side::Passage };
        let vector = &embedder.embed(side, &[asked["text"].as_str().unwrap_or_default()])?[0];
        println!("{}", serde_json::to_string(vector)?);
    }
    Ok(())
}
