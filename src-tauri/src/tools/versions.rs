//! This device's part in a tool's versions. Making a tool makes this device
//! its author and publishes its first version; installing someone's tool
//! checks that its author published exactly that bundle; the author
//! publishes newer versions, and a tool moves to the newest one when it is
//! opened.
//!
//! What a version is, and what makes one sound, is the tool's node's to
//! say. Here are the tool's bundle on this device and its record in the
//! personal space.

use std::{sync::Arc, time::Duration};

use tool::{
    BundleHash, GENESIS_PATH, GenesisNonce, NetworkId, OpHash, Tool, ToolBundle, ToolError,
    tool_name,
};
use tool_store::MAX_BLOB_BYTES;

use super::{Tools, ToolsError, locked, off_the_runtime};
use crate::app_node::ToolRecord;

/// How long installing waits for the author's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// A tool whose files passed `check`, for the person to install or not.
#[derive(Debug)]
pub enum CheckedTool {
    /// Its files named no author, so this device made a tool of them:
    /// installing it publishes its first version.
    MadeHere(Tool),
    /// Someone's, in a version its author published, called `name`.
    Published { tool: Tool, name: String },
}

impl CheckedTool {
    pub fn tool(&self) -> &Tool {
        match self {
            CheckedTool::MadeHere(tool) | CheckedTool::Published { tool, .. } => tool,
        }
    }
}

/// The tool these files make, if its rules keep the scenarios it comes with.
async fn keeping_its_scenarios(bundle: ToolBundle) -> Result<Tool, ToolsError> {
    off_the_runtime(move || {
        let tool = bundle.compile()?;
        let broken = tool.check_scenarios();
        if !broken.is_empty() {
            return Err(ToolError(broken).into());
        }
        Ok(tool)
    })
    .await
}

impl Tools {
    /// These files as a tool this device makes now. Nothing of it exists
    /// anywhere until its first version is published.
    pub(crate) fn made_here(&self, files: ToolBundle) -> Result<ToolBundle, ToolsError> {
        let nonce = GenesisNonce::from(uuid::Uuid::new_v4().into_bytes());
        Ok(files.made_by(self.me()?, nonce))
    }

    /// Checks a tool's files before it is installed: its rules must keep
    /// the scenarios it comes with. Files that name no author are nobody's:
    /// this device makes a tool of them, which is dropped unless it is
    /// installed. Files that name one must be a version that author
    /// published, which the tool's network says. Gives the id of the tool
    /// if it is installed already.
    pub async fn check(
        &self,
        bundle: ToolBundle,
    ) -> Result<Result<CheckedTool, NetworkId>, ToolsError> {
        if !bundle.files().contains_key(GENESIS_PATH) {
            let made = keeping_its_scenarios(self.made_here(bundle)?).await?;
            return Ok(Ok(CheckedTool::MadeHere(made)));
        }
        // Once, here: the versions that follow are its author's to check.
        let tool = keeping_its_scenarios(bundle).await?;
        let network = tool.network_id();
        if self.installed(network).is_some() {
            return Ok(Err(network));
        }
        let tool = Arc::new(tool);
        // Somewhere of its own, gone once the answer is known: nothing of a
        // tool that was only looked at stays on the device.
        let passing = tool_node::ToolNodeConfig {
            tool: tool.clone(),
            // Its author's versions, which it waits for, say.
            name: String::new(),
            credentials: self.files.credentials()?,
            blobs: self.blobs.clone(),
            relays: self.relays.clone(),
            iroh_relay: self.iroh_relay.clone(),
            dir: self.files.passing_network_dir()?,
        };
        let published = tool_node::published_by_its_author(passing, VERSIONS_TIMEOUT).await?;
        let Some(name) = published else {
            return Err(ToolsError::Refused(
                "this tool could not be checked: its author's versions have not arrived, or this is not one of them"
                    .to_string(),
            ));
        };
        let tool = Arc::unwrap_or_clone(tool);
        Ok(Ok(CheckedTool::Published { tool, name }))
    }

    /// Installs a checked tool; gives its id. One made here is called
    /// `name`; anyone else's, what its author calls it.
    pub async fn install(
        &self,
        checked: CheckedTool,
        name: Option<&str>,
    ) -> Result<NetworkId, ToolsError> {
        let _changing = self.changing.lock().await;
        match checked {
            CheckedTool::MadeHere(made) => {
                let name = name
                    .and_then(tool_name)
                    .ok_or_else(|| ToolsError::Refused("a tool needs a name".to_string()))?;
                self.begin(Arc::new(made), name).await
            }
            CheckedTool::Published { tool, name } => {
                let network = tool.network_id();
                if self.installed(network).is_some() {
                    return Ok(network);
                }
                let bundle_hash = self.blobs.put_bundle(tool.bundle()).await?.0;
                self.keep(Arc::new(tool), name, bundle_hash).await
            }
        }
    }

    /// Installs a tool this device made in its editor, called `name`, from the
    /// files of its first version, which must keep the scenarios they come
    /// with; gives its id.
    pub async fn install_made_here(
        &self,
        name: String,
        first: ToolBundle,
    ) -> Result<NetworkId, ToolsError> {
        let made = keeping_its_scenarios(first).await?;
        let _changing = self.changing.lock().await;
        self.begin(Arc::new(made), name).await
    }

    /// Publishes the first version of a tool this device made, and installs
    /// it; gives its id. Whoever calls holds the tool's changes.
    pub(super) async fn begin(
        &self,
        made: Arc<Tool>,
        name: String,
    ) -> Result<NetworkId, ToolsError> {
        let bundle_hash = self.publish(&made, &made, name.clone(), None).await?;
        self.keep(made, name, bundle_hash).await
    }

    /// Keeps the bundle the tool runs and writes its record; gives its id.
    async fn keep(
        &self,
        tool: Arc<Tool>,
        name: String,
        bundle_hash: BundleHash,
    ) -> Result<NetworkId, ToolsError> {
        let network_id = tool.network_id();
        self.blobs.keep_running(network_id, bundle_hash).await?;
        locked(&self.compiled).insert(network_id, tool);
        self.save_record(ToolRecord {
            network_id,
            name,
            bundle_hash,
        })
        .await?;
        Ok(network_id)
    }

    /// Publishes `next`, called `name`, as the newest version of the tool this
    /// device runs as `running`, in its network, saying which change request
    /// it takes in if it does; gives the hash of its bundle, which the version
    /// names and so takes to everyone who has the tool.
    async fn publish(
        &self,
        running: &Arc<Tool>,
        next: &Arc<Tool>,
        name: String,
        accepts: Option<OpHash>,
    ) -> Result<BundleHash, ToolsError> {
        // Kept until the version names it.
        let (bundle_hash, _kept) = self.blobs.put_bundle(next.bundle()).await?;
        let rules = next.rules_hash();
        self.with_node(running.clone(), async |node| {
            node.versions()
                .publish_version(name, bundle_hash, rules, accepts)
                .await?;
            // Heard at once, so that what it changed is told before this
            // resolves.
            self.hear_versions(node).await?;
            Ok::<_, ToolsError>(bundle_hash)
        })
        .await?
    }

    /// Makes sure the relay holds the bundle the tool runs; gives the hash a
    /// link names it by.
    pub async fn share(&self, tool_id: NetworkId) -> Result<BundleHash, ToolsError> {
        let record = self.record(tool_id)?;
        if self.relays.is_none() {
            return Err(ToolsError::Refused(
                "there is no relay to share tools through".to_string(),
            ));
        }
        let tool = self.get(tool_id).await?;
        let bundle = record.bundle_hash;
        self.with_node(tool, async |node| node.blobs().upload_bundle(bundle).await)
            .await??;
        Ok(bundle)
    }

    /// Publishes `next`, called `name`, built on the version this device runs
    /// as `running` and recorded as `record`, as the tool's newest version, as
    /// its author, and moves to it; gives the hash of its bundle. `accepts`
    /// names the change request it comes from, if it does. Whoever calls holds
    /// the tool's changes.
    pub(super) async fn publish_next(
        &self,
        record: ToolRecord,
        running: &Arc<Tool>,
        next: Arc<Tool>,
        name: String,
        accepts: Option<OpHash>,
    ) -> Result<BundleHash, ToolsError> {
        let published = self.publish(running, &next, name.clone(), accepts);
        let bundle_hash = published.await?;
        self.move_to(ToolRecord { name, ..record }, next, bundle_hash)
            .await?;
        Ok(bundle_hash)
    }

    /// Makes the tool run another bundle, called as `record` now says, which
    /// this device has, and keeps
    /// it instead of the one it ran. Whoever calls holds the tool's changes.
    pub(super) async fn move_to(
        &self,
        record: ToolRecord,
        tool: Arc<Tool>,
        bundle_hash: BundleHash,
    ) -> Result<(), ToolsError> {
        self.blobs
            .keep_running(record.network_id, bundle_hash)
            .await?;
        locked(&self.compiled).insert(record.network_id, tool);
        self.save_record(ToolRecord {
            bundle_hash,
            ..record
        })
        .await?;
        Ok(())
    }
}

/// These files, called `name`, as the version after `current`, the tool
/// recorded as `record`, compiled. Refused if nothing changes, or a file is
/// larger than a blob may be.
pub(super) async fn next_version(
    files: ToolBundle,
    name: &str,
    current: &Tool,
    record: &ToolRecord,
) -> Result<Arc<Tool>, ToolsError> {
    let next = files.as_version_after(current);
    if let Some((path, _)) = next
        .files()
        .iter()
        .find(|(_, contents)| contents.len() as u64 > MAX_BLOB_BYTES)
    {
        return Err(ToolsError::Refused(format!(
            "{path} is larger than {MAX_BLOB_BYTES} bytes"
        )));
    }
    if next.hash() == record.bundle_hash && name == record.name {
        return Err(ToolsError::Refused("nothing changed".to_string()));
    }
    Ok(Arc::new(
        off_the_runtime(move || Ok(next.compile()?)).await?,
    ))
}

#[cfg(test)]
mod tests;
