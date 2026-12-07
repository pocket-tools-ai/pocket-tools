//! Sharing tools through the tool repository server. Every installed tool's
//! zip is kept in this device's repository, which serves it over iroh; sharing
//! pushes it to the server, and a link names it by its hash.

use std::sync::Arc;

use iroh::{Endpoint, EndpointId};
use iroh_blobs::Hash;
use tokio::sync::OnceCell;
use tool_repository::{ToolRepository, client};

#[derive(thiserror::Error, Debug)]
pub enum SharingError {
    #[error("there is no tool repository server to share through")]
    NoServer,
    #[error("the tool repository server could not be reached: {0}")]
    Server(String),
    #[error("this tool was installed before tools could be shared: install it again to share it")]
    NotKept,
    #[error("{0} is not a tool's hash")]
    NotAHash(String),
    #[error("the tool could not be sent or fetched: {0}")]
    Transfer(String),
}

/// Set by `just dev`, or at build time, to the tool repository server.
pub fn tool_repository_url() -> Option<String> {
    std::env::var("TOOL_REPOSITORY_URL")
        .ok()
        .or_else(|| option_env!("TOOL_REPOSITORY_URL").map(str::to_string))
}

pub struct Sharing {
    repository: Arc<ToolRepository>,
    endpoint: Endpoint,
    server_url: Option<String>,
    server_id: OnceCell<EndpointId>,
}

impl Sharing {
    pub fn new(repository: Arc<ToolRepository>, endpoint: Endpoint) -> Self {
        Sharing {
            repository,
            endpoint,
            server_url: tool_repository_url(),
            server_id: OnceCell::new(),
        }
    }

    pub fn repository(&self) -> &Arc<ToolRepository> {
        &self.repository
    }

    /// Hands a kept tool to the server, so a link to it works while this
    /// device is off.
    pub async fn push(&self, hash: &str) -> Result<(), SharingError> {
        if !self
            .repository
            .is_kept(hash)
            .await
            .map_err(|error| SharingError::Transfer(error.to_string()))?
        {
            return Err(SharingError::NotKept);
        }
        let server = self.server().await?;
        client::push(
            &self.endpoint,
            self.repository.blobs(),
            server,
            parse(hash)?,
        )
        .await
        .map_err(|error| SharingError::Transfer(error.to_string()))
    }

    /// The tool a link names, fetched from the server. Check it before
    /// installing it: no device trusts another's verdict.
    pub async fn fetch(&self, hash: &str) -> Result<Vec<u8>, SharingError> {
        let server = self.server().await?;
        let zip = client::fetch(
            &self.endpoint,
            self.repository.blobs(),
            server,
            parse(hash)?,
        )
        .await
        .map_err(|error| SharingError::Transfer(error.to_string()))?;
        Ok(zip.to_vec())
    }

    async fn server(&self) -> Result<EndpointId, SharingError> {
        let url = self.server_url.as_deref().ok_or(SharingError::NoServer)?;
        self.server_id
            .get_or_try_init(|| async {
                let health: serde_json::Value = reqwest::get(format!("{url}/health"))
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(|error| SharingError::Server(error.to_string()))?
                    .json()
                    .await
                    .map_err(|error| SharingError::Server(error.to_string()))?;
                health["endpointId"]
                    .as_str()
                    .and_then(|id| id.parse().ok())
                    .ok_or_else(|| SharingError::Server("it gave no endpoint id".to_string()))
            })
            .await
            .copied()
    }
}

fn parse(hash: &str) -> Result<Hash, SharingError> {
    hash.parse()
        .map_err(|_| SharingError::NotAHash(hash.to_string()))
}
