use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use claude_agent::{ClaudeAgent, HttpMessagesApi};
use coding_agent::CodingAgent;

use crate::{
    filesystem::FileSystem,
    tools::{self, LoadedTools, ToolDraft},
};

/// What the app knows about how every tool is built, whatever its template.
const AGENT_INSTRUCTIONS: &str = include_str!("../../toolkit/agent-instructions.md");

#[cfg(not(feature = "e2e-tests"))]
const ANTHROPIC_API_KEY: Option<&str> = option_env!("ANTHROPIC_API_KEY");
// End-to-end runs must never spend money on the model.
#[cfg(feature = "e2e-tests")]
const ANTHROPIC_API_KEY: Option<&str> = None;

type Agent = ClaudeAgent<HttpMessagesApi>;

/// One conversation with the coding model per tool being edited, from its
/// first draft until the person leaves the obrador.
#[derive(Default)]
pub struct EditingSessions(Mutex<HashMap<String, Arc<Agent>>>);

impl EditingSessions {
    fn agent(
        &self,
        tool_id: &str,
        schema_validator: &Arc<JsonSchemaValidator>,
        sandbox: &Arc<QuickJsSandbox>,
    ) -> Result<Arc<Agent>, String> {
        let mut sessions = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(agent) = sessions.get(tool_id) {
            return Ok(agent.clone());
        }
        let api_key = ANTHROPIC_API_KEY.ok_or(
            "This build has no key for the coding model: add ANTHROPIC_API_KEY to .env.local and rebuild.",
        )?;
        let api = HttpMessagesApi::new(api_key).map_err(|error| error.to_string())?;
        let agent = Arc::new(ClaudeAgent::new(
            api,
            AGENT_INSTRUCTIONS,
            schema_validator.clone(),
            sandbox.clone(),
        ));
        sessions.insert(tool_id.to_string(), agent.clone());
        Ok(agent)
    }

    pub fn end(&self, tool_id: &str) {
        let mut sessions = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        sessions.remove(tool_id);
    }
}

/// Resolves with what the agent says it changed.
pub async fn change_tool(
    files: &FileSystem,
    schema_validator: &Arc<JsonSchemaValidator>,
    sandbox: &Arc<QuickJsSandbox>,
    loaded: &LoadedTools,
    sessions: &EditingSessions,
    tool_id: &str,
    request: &str,
) -> Result<String, String> {
    let agent = sessions.agent(tool_id, schema_validator, sandbox)?;
    let mut bundle = loaded
        .get(tool_id)
        .map_err(|error| error.to_string())?
        .bundle();
    // A failed edit leaves the tool as it was.
    let said = agent
        .edit(request, &mut bundle)
        .await
        .map_err(|error| error.to_string())?;
    tools::save(files, tool_id, &bundle).map_err(|error| error.to_string())?;
    loaded.forget(tool_id);
    Ok(said)
}

pub fn first_draft_request(draft: &ToolDraft) -> String {
    format!(
        "This tool was just created from a template and is called \"{}\". The person who wants it \
         described it like this: \"{}\". Turn the template into a minimal first version of that: \
         change what it shows and what it stores so it does this one job, and redraw icon.svg to \
         match. Keep it small; they will ask for more afterwards.",
        draft.name, draft.purpose
    )
}
