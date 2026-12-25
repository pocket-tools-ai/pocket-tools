//! `ask` from end to end: the tools whose queries are closest to the
//! instruction, the model calling those queries one by one, each allowed by
//! the person right before it runs, and the schema filled.

use anyhow::Result;
use serde_json::Value;

use crate::{Ask, Called, Embedder, Filled, Filler, Query, Ran, Side, cosine};

/// A tool installed on this device, as the engine sees it.
pub trait InstalledTool {
    fn name(&self) -> String;
    fn queries(&self) -> Vec<Query>;
    fn run(&self, query: &str) -> Result<Value>;
}

/// The person's answer to "<asker> wants to see <query> of <tool>".
pub trait Permissions {
    fn allow(&mut self, asker: &str, tool: &str, query: &Query) -> bool;
}

pub struct Engine {
    pub embedder: Embedder,
    pub filler: Filler,
    /// How many tools the router hands the model.
    pub tools_considered: usize,
}

/// What `ask` did, for whoever watches it.
#[derive(Debug, Default)]
pub struct Asked {
    pub considered: Vec<String>,
    pub ran: Vec<Called>,
    pub refused: Vec<String>,
}

impl Engine {
    pub fn ask(
        &self,
        asker: &str,
        today: &str,
        date: &str,
        instruction: &str,
        schema: &Value,
        installed: &[&dyn InstalledTool],
        permissions: &mut dyn Permissions,
    ) -> Result<(Filled, Asked)> {
        let others: Vec<&&dyn InstalledTool> = installed
            .iter()
            .filter(|tool| tool.name() != asker)
            .collect();
        // A tool is found by its name and what its queries say they give.
        let texts: Vec<String> = others
            .iter()
            .map(|tool| {
                let queries: Vec<String> =
                    tool.queries().into_iter().map(|q| q.description).collect();
                format!("{}: {}", tool.name(), queries.join(" "))
            })
            .collect();
        let passages = self.embedder.embed(
            Side::Passage,
            &texts.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
        let query = &self.embedder.embed(Side::Query, &[instruction])?[0];
        let mut ranked: Vec<usize> = (0..others.len()).collect();
        ranked
            .sort_by(|&a, &b| cosine(query, &passages[b]).total_cmp(&cosine(query, &passages[a])));
        ranked.truncate(self.tools_considered);

        let mut asked = Asked::default();
        let mut offered: Vec<(Query, &dyn InstalledTool)> = Vec::new();
        for &i in &ranked {
            asked.considered.push(others[i].name());
            for mut q in others[i].queries() {
                q.tool = others[i].name();
                offered.push((q, *others[i]));
            }
        }
        let ask = Ask {
            today: today.to_string(),
            date: date.to_string(),
            instruction: instruction.to_string(),
            schema: schema.clone(),
            queries: offered.iter().map(|(q, _)| q.clone()).collect(),
            examples: Vec::new(),
        };
        let (filled, _) = self.filler.ask(&ask, |query| {
            let Some((query, tool)) = offered.iter().find(|(q, _)| q.name == query.name) else {
                return Ran::Refused;
            };
            if !permissions.allow(asker, &tool.name(), query) {
                asked.refused.push(query.name.clone());
                return Ran::Refused;
            }
            match tool.run(&query.name) {
                Ok(result) => {
                    asked.ran.push(Called {
                        args: None,
                        name: query.name.clone(),
                        result: result.clone(),
                    });
                    Ran::Result(result)
                }
                Err(error) => Ran::Result(serde_json::json!({ "error": error.to_string() })),
            }
        })?;
        Ok((filled, asked))
    }
}
