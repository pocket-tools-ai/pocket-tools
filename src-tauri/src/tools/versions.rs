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

use tool::{BundleHash, Tool, ToolBundle, ToolError};
use tool_node::MAX_BLOB_BYTES;

use super::{Tools, ToolsError, locked, off_the_runtime};
use crate::app_node::ToolRecord;

/// How long installing waits for the author's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);
/// How long sharing waits for the mailbox to hold the tool.
const SHARING_TIMEOUT: Duration = Duration::from_secs(60);

impl Tools {
    /// Checks a tool's bundle before it is installed: its rules must keep
    /// the scenarios it comes with. One that is nobody's yet will become
    /// this device's own. One that is someone's must be a version its
    /// author published, which its network says. Gives the id of the tool
    /// if it is installed already.
    pub async fn check(&self, bundle: ToolBundle) -> Result<Result<Tool, String>, ToolsError> {
        let tool = off_the_runtime(move || {
            let tool = bundle.compile()?;
            // Once, here: the versions that follow are its author's to check.
            let broken = tool.check_scenarios();
            if !broken.is_empty() {
                return Err(ToolError(broken).into());
            }
            Ok(tool)
        })
        .await?;
        if tool.genesis().is_none() {
            return Ok(Ok(tool));
        }
        let network = tool.network_id();
        if self.installed(network).is_some() {
            return Ok(Err(network.to_string()));
        }
        let tool = Arc::new(tool);
        // Somewhere of its own, gone once the answer is known: nothing of a
        // tool that was only looked at stays on the device.
        let scratch = format!("checking-{}", uuid::Uuid::new_v4().simple());
        let published = tool_node::published_by_its_author(
            tool.clone(),
            self.files.credentials()?,
            self.blobs.clone(),
            &self.files.network_dir(&scratch)?,
            self.mailbox_url.as_deref(),
            VERSIONS_TIMEOUT,
        )
        .await?;
        if !published {
            return Err(ToolsError::Refused(
                "this tool could not be checked: its author's versions have not arrived, or this is not one of them"
                    .to_string(),
            ));
        }
        Ok(Ok(Arc::unwrap_or_clone(tool)))
    }

    /// Installs a checked tool; gives its id. One that was nobody's becomes
    /// this device's: it gets its genesis, which the tool is named after
    /// from then on, and it is published as its first version.
    pub async fn install(&self, checked: Tool) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let joining = checked.genesis().is_some();
        let tool = if joining {
            checked
        } else {
            let nonce = uuid::Uuid::new_v4().simple().to_string();
            let bundle = checked.bundle().clone().made_by(&self.me()?, &nonce);
            off_the_runtime(move || Ok(bundle.compile()?)).await?
        };
        let network = tool.network_id();
        if self.installed(network).is_some() {
            return Ok(network.to_string());
        }
        self.add(Arc::new(tool), joining).await
    }

    /// Keeps the tool's bundle and writes its record; gives its id. One
    /// `joining` someone's tool has its versions already. Any other is this
    /// device's own and new: it is published as its first version.
    /// Whoever calls holds the tool's changes.
    pub(super) async fn add(&self, tool: Arc<Tool>, joining: bool) -> Result<String, ToolsError> {
        let bundle_hash = if joining {
            self.blobs.put_bundle(tool.bundle()).await?.0
        } else {
            self.publish(&tool, &tool, None).await?
        };
        self.blobs
            .keep_running(tool.network_id(), bundle_hash)
            .await?;
        let tool_id = tool.network_id().to_string();
        let network_id = tool.network_id();
        locked(&self.compiled).insert(tool_id.clone(), tool);
        self.save_record(ToolRecord {
            network_id,
            bundle_hash,
        })
        .await?;
        Ok(tool_id)
    }

    /// Publishes `next` as the newest version of the tool this device runs
    /// as `running`, in its network, saying which change request it takes
    /// in if it does; gives the hash of its bundle, which the version names
    /// and so takes to everyone who has the tool.
    async fn publish(
        &self,
        running: &Arc<Tool>,
        next: &Arc<Tool>,
        accepts: Option<&str>,
    ) -> Result<BundleHash, ToolsError> {
        // Kept until the version names it.
        let (bundle_hash, _kept) = self.blobs.put_bundle(next.bundle()).await?;
        let rules = next.rules_hash();
        self.with_node(running.clone(), async |node| {
            node.publish_version(bundle_hash, rules, accepts).await?;
            Ok::<_, ToolsError>(bundle_hash)
        })
        .await?
    }

    /// Makes sure the mailbox holds the bundle the tool runs; gives the
    /// hash a link names it by.
    pub async fn share(&self, tool_id: &str) -> Result<BundleHash, ToolsError> {
        let record = self.record(tool_id)?;
        if self.mailbox_url.is_none() {
            return Err(ToolsError::Refused(
                "there is no mailbox to share tools through".to_string(),
            ));
        }
        let tool = self.get(tool_id).await?;
        let bundle = record.bundle_hash;
        let held = self
            .with_node(tool, async |node| {
                node.hand_bundle_to_mailboxes(bundle, SHARING_TIMEOUT).await
            })
            .await?;
        if !held {
            return Err(ToolsError::Refused(
                "the mailbox could not be handed the tool: try again in a moment".to_string(),
            ));
        }
        Ok(bundle)
    }

    /// Publishes `next`, built on the version this device runs as `running`
    /// and recorded as `record`, as the tool's newest version, as its author,
    /// and moves to it; gives the hash of its bundle. `accepts` names the
    /// change request it comes from, if it does. Whoever calls holds the
    /// tool's changes.
    pub(super) async fn publish_next(
        &self,
        record: ToolRecord,
        running: &Arc<Tool>,
        next: Arc<Tool>,
        accepts: Option<&str>,
    ) -> Result<BundleHash, ToolsError> {
        let bundle_hash = self.publish(running, &next, accepts).await?;
        self.move_to(record, next, bundle_hash).await?;
        Ok(bundle_hash)
    }

    /// Makes the tool run another bundle, which this device has, and keeps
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
        locked(&self.compiled).insert(record.tool_id(), tool);
        self.save_record(ToolRecord {
            bundle_hash,
            ..record
        })
        .await?;
        Ok(())
    }
}

/// These files as the version after `current`, the tool that runs the bundle
/// `running`, compiled. Refused if it is that bundle again, or a file is
/// larger than a blob may be.
pub(super) async fn next_version(
    files: ToolBundle,
    current: &Tool,
    running: BundleHash,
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
    if next.hash() == running {
        return Err(ToolsError::Refused("nothing changed".to_string()));
    }
    Ok(Arc::new(
        off_the_runtime(move || Ok(next.compile()?)).await?,
    ))
}

#[cfg(test)]
mod tests;
