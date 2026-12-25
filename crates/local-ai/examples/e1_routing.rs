//! E1: does the instruction find the tools it needs among the installed
//! ones? `cargo run --release --example e1_routing -- <embedding.gguf>...`
//!
//! Each tool is compared three ways: by its description alone, by its
//! description and its read functions' in one text, and by the closest of
//! those texts taken one by one.

use std::{collections::BTreeMap, path::PathBuf, time::Instant};

use local_ai::{Embedder, Side, cosine};
use serde::Deserialize;

#[derive(Deserialize)]
struct Tool {
    description: String,
    reads: Vec<ReadFunction>,
}

#[derive(Deserialize)]
struct ReadFunction {
    description: String,
}

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    instruction: String,
    tools: Vec<String>,
}

fn main() -> anyhow::Result<()> {
    let catalog: BTreeMap<String, Tool> =
        serde_json::from_str(include_str!("../spike/catalog.json"))?;
    let sets = [
        (
            "escrites amb el disseny",
            include_str!("../spike/e1_routing.json"),
        ),
        ("de control", include_str!("../spike/e1_heldout.json")),
    ];
    let names: Vec<&String> = catalog.keys().collect();
    let k: usize = std::env::var("K")
        .ok()
        .and_then(|k| k.parse().ok())
        .unwrap_or(3);
    for path in std::env::args().skip(1).map(PathBuf::from) {
        let loading = Instant::now();
        let embedder = Embedder::load(&path, 8)?;
        println!(
            "\n## {} (càrrega {:?})",
            path.file_name().unwrap().to_string_lossy(),
            loading.elapsed()
        );
        let descriptions: Vec<&str> = catalog.values().map(|t| t.description.as_str()).collect();
        let joined: Vec<String> = catalog
            .values()
            .map(|t| {
                let reads: Vec<&str> = t.reads.iter().map(|r| r.description.as_str()).collect();
                format!("{} {}", t.description, reads.join(" "))
            })
            .collect();
        let by_description = embedder.embed(Side::Passage, &descriptions)?;
        let by_joined = embedder.embed(
            Side::Passage,
            &joined.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
        let mut by_each: Vec<Vec<Vec<f32>>> = Vec::new();
        for tool in catalog.values() {
            let mut texts = vec![tool.description.as_str()];
            texts.extend(tool.reads.iter().map(|r| r.description.as_str()));
            by_each.push(embedder.embed(Side::Passage, &texts)?);
        }
        for (set, json) in sets {
            let cases: Cases = serde_json::from_str(json)?;
            let mut slowest = std::time::Duration::ZERO;
            let mut hits = [0usize; 3];
            let mut misses = Vec::new();
            for case in &cases.cases {
                let started = Instant::now();
                let query = &embedder.embed(Side::Query, &[&case.instruction])?[0];
                slowest = slowest.max(started.elapsed());
                let scores: [Vec<f32>; 3] = [
                    by_description.iter().map(|v| cosine(query, v)).collect(),
                    by_joined.iter().map(|v| cosine(query, v)).collect(),
                    by_each
                        .iter()
                        .map(|vs| vs.iter().map(|v| cosine(query, v)).fold(f32::MIN, f32::max))
                        .collect(),
                ];
                for (way, score) in scores.iter().enumerate() {
                    let mut ranked: Vec<usize> = (0..names.len()).collect();
                    ranked.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
                    let top: Vec<&str> = ranked[..k].iter().map(|&i| names[i].as_str()).collect();
                    if case.tools.iter().all(|t| top.contains(&t.as_str())) {
                        hits[way] += 1;
                    } else if way == 1 {
                        misses.push(format!(
                            "    {:?} → {:?} (calia {:?})",
                            case.instruction, top, case.tools
                        ));
                    }
                }
            }
            let n = cases.cases.len();
            let pct = |h: usize| 100.0 * h as f32 / n as f32;
            println!(
                "- {set} ({n}): descripció {:.0}% · descripció+lectures {:.0}% · la més propera {:.0}% (instrucció més lenta {slowest:?})",
                pct(hits[0]),
                pct(hits[1]),
                pct(hits[2])
            );
            for miss in misses {
                println!("{miss}");
            }
        }
    }
    Ok(())
}
