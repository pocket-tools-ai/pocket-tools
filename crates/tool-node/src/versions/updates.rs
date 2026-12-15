//! Moving along a tool's versions: when a device opens a tool, it checks
//! the bundle its author's newest version names, which arrives like any
//! blob an operation names, for the tool to move to. Since a file that did
//! not change keeps its hash, only the changed files travel.
//!
//! A version never moves or rewrites data: the tool's network stays the
//! same, every operation is still judged by the rules it was written under,
//! and each bundle carries the rules of the versions before it. So the worst
//! a version can do is read old data badly, which the next one can put
//! right.

use std::{path::Path, sync::Arc, time::Duration};

use tokio::sync::broadcast::error::RecvError;
use tool::{BundleHash, Tool};

use super::VersionsTopic;
use crate::{Blobs, Credentials, RelayUrl, Relays, ToolNode, ToolNodeError, Version};

/// Where a device stands with the author's newest version.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// It runs it.
    UpToDate,
    /// Arrived and checked: the tool it makes, and its bundle.
    Ready { tool: Arc<Tool>, bundle: BundleHash },
    /// Its bundle has not arrived yet: not the author's doing.
    Later(String),
    /// Not a version this device can move to: it stays on the one it has,
    /// and looks again the next time.
    Refused(String),
}

/// Why a device that runs `current` can't move to `tool`, the bundle the
/// version `newest` names, if it can't. `versions` are all the author
/// published up to it.
fn sound(
    tool: &Tool,
    current: &Tool,
    newest: &Version,
    versions: &[Version],
) -> Result<(), String> {
    if tool.genesis() != current.genesis() {
        return Err("its bundle is another tool's".to_string());
    }
    if tool.rules_hash() != newest.rules {
        return Err("its rules are not the ones it names".to_string());
    }
    // Everything written so far keeps the rules it is judged by.
    if versions
        .iter()
        .any(|version| tool.rules(&version.rules).is_none())
    {
        return Err("it does not carry the rules of the versions before it".to_string());
    }
    Ok(())
}

impl VersionsTopic {
    /// Looks at the versions the author published and, if the newest does
    /// not name the bundle this device runs, checks the one it names, once
    /// it has arrived: the same tool, with the rules the version names,
    /// carrying the rules of every version before it.
    pub async fn update(&self, running: BundleHash) -> Result<Update, ToolNodeError> {
        let versions = self.list_versions()?;
        let Some(newest) = versions.last() else {
            return Ok(Update::UpToDate);
        };
        if newest.bundle == running {
            return Ok(Update::UpToDate);
        }
        let bundle = self
            .blobs
            .blobs
            .read_bundle(newest.bundle)
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        let Some(bundle) = bundle else {
            return Ok(Update::Later(
                "the newest version's bundle has not arrived yet".to_string(),
            ));
        };
        // The author named exactly these files: what is wrong with them is
        // theirs.
        let compiled = tokio::task::spawn_blocking(move || bundle.compile())
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        let tool = match compiled {
            Ok(tool) => tool,
            Err(problems) => return Ok(Update::Refused(problems.to_string())),
        };
        if let Err(reason) = sound(&tool, self.store.tool(), newest, &versions) {
            return Ok(Update::Refused(reason));
        }
        Ok(Update::Ready {
            tool: Arc::new(tool),
            bundle: newest.bundle,
        })
    }
}

/// Whether the author `tool`'s genesis names has published exactly this
/// bundle, for someone who does not have the tool yet: joins its network in
/// `dir` for as long as it takes the author's versions to arrive, up to
/// `patience`, and leaves nothing behind.
pub async fn published_by_its_author(
    tool: Arc<Tool>,
    credentials: Credentials,
    blobs: Blobs,
    dir: &Path,
    relays: Option<Relays>,
    iroh_relay: Option<RelayUrl>,
    patience: Duration,
) -> Result<bool, ToolNodeError> {
    let bundle = tool.bundle().hash();
    let network = tool.network_id();
    let published = async {
        let node =
            ToolNode::open(tool, credentials, blobs.clone(), relays, iroh_relay, dir).await?;
        // Listening before the first read, so a version that arrives in between
        // is not missed.
        let mut events = node.versions().events();
        let arrived = async {
            loop {
                let versions = node.versions().list_versions();
                if versions.is_ok_and(|versions| versions.iter().any(|v| v.bundle == bundle)) {
                    return true;
                }
                if let Err(RecvError::Closed) = events.recv().await {
                    return false;
                }
            }
        };
        let published = tokio::time::timeout(patience, arrived)
            .await
            .unwrap_or(false);
        node.close().await;
        Ok(published)
    }
    .await;
    // Whatever happened, nothing of it stays.
    let _ = blobs.forget_tool(network).await;
    let _ = std::fs::remove_dir_all(dir);
    published
}
