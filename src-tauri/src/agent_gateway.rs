//! This app's side of the agent gateway, which holds the keys of the tool
//! editor's models: who is signed in there, and what is asked of it besides
//! the coding model's calls.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};
use tool_editor::{GatewayModel, Model};

/// How long the agent gateway may take to sign someone in or take a plan.
const PATIENCE: Duration = Duration::from_secs(30);

#[derive(thiserror::Error, Debug)]
pub enum GatewayError {
    #[error("this build has no agent gateway to reach the tool editor's models through")]
    NoGateway,
    #[error("{0}")]
    Refused(String),
}

pub struct AgentGateway {
    url: Option<String>,
    http: reqwest::Client,
    /// The session of whoever is signed in, as the gateway gave it out: it
    /// goes with every call there, and the gateway takes what the models
    /// cost from that person's plan.
    session: Arc<Mutex<Option<String>>>,
}

impl AgentGateway {
    /// `url` is where the agent gateway answers.
    pub fn new(url: Option<String>) -> Self {
        AgentGateway {
            url: url.map(|url| url.trim_end_matches('/').to_string()),
            http: reqwest::Client::new(),
            session: Arc::default(),
        }
    }

    fn url(&self) -> Result<&str, GatewayError> {
        self.url.as_deref().ok_or(GatewayError::NoGateway)
    }

    fn session(&self) -> Option<String> {
        self.session
            .lock()
            .expect("nothing panics while holding it")
            .clone()
    }

    /// The coding model behind the gateway, called as whoever is signed in
    /// at the time.
    pub fn model(&self) -> Option<Arc<dyn Model>> {
        let session = self.session.clone();
        let session = move || {
            session
                .lock()
                .expect("nothing panics while holding it")
                .clone()
        };
        let model = GatewayModel::new(self.url.as_deref()?, Arc::new(session));
        Some(Arc::new(model))
    }

    /// Asks the gateway for something as whoever is signed in.
    async fn ask(&self, path: &str, body: Value) -> Result<Value, GatewayError> {
        let refused = |why: String| GatewayError::Refused(why);
        let mut asking = self
            .http
            .post(format!("{}{path}", self.url()?))
            .timeout(PATIENCE)
            .json(&body);
        if let Some(session) = self.session() {
            asking = asking.bearer_auth(session);
        }
        let answer = asking
            .send()
            .await
            .map_err(|error| refused(error.to_string()))?;
        let status = answer.status();
        let answer: Value = answer.json().await.unwrap_or_default();
        if !status.is_success() {
            let told = answer.get("error").and_then(Value::as_str);
            return Err(refused(
                told.unwrap_or("the agent gateway refused").to_string(),
            ));
        }
        Ok(answer)
    }

    /// Signs someone in with the token the phone's own sheet gave for
    /// them. Resolves with their session, which the interface keeps for
    /// the next time the app starts.
    pub async fn sign_in(&self, provider: &str, token: &str) -> Result<String, GatewayError> {
        let who = json!({ "provider": provider, "token": token });
        let answer = self.ask("/session", who).await?;
        let session = answer.get("session").and_then(Value::as_str);
        let session = session.ok_or_else(|| GatewayError::Refused("no session".to_string()))?;
        self.set_session(Some(session.to_string()));
        Ok(session.to_string())
    }

    /// The session the interface kept from an earlier sign-in, or none once
    /// it ran out.
    pub fn set_session(&self, session: Option<String>) {
        *self
            .session
            .lock()
            .expect("nothing panics while holding it") = session;
    }

    /// Hands over the plan this phone's store sold, for whoever is signed
    /// in: `{ platform, token, product }`.
    pub async fn hand_over_plan(&self, plan: Value) -> Result<(), GatewayError> {
        self.ask("/purchases", plan).await.map(|_| ())
    }

    /// What the interface needs to talk to the voice model: whose protocol
    /// it speaks, the gateway's socket the talk goes through, and the
    /// session the socket is told first.
    pub fn voice_session(&self) -> Result<Value, GatewayError> {
        Ok(json!({
            "provider": "gemini-live",
            "url": format!("{}/voice/live", self.url()?.replacen("http", "ws", 1)),
            "session": self.session(),
        }))
    }
}
