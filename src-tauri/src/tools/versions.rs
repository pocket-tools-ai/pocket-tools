//! This device's part in a tool's versions. Making a tool makes this device
//! its author and publishes its first version; installing someone's tool
//! checks that its author published exactly that bundle; the author
//! publishes newer versions, and a tool moves to the newest one when it is
//! opened.
//!
//! What a version is, and what makes one sound, is the tool's node's to
//! say. Here are the tool's files on this device and its record in the
//! personal space.

use std::{sync::Arc, time::Duration};

use tool::{BundleHash, Tool, ToolBundle, ToolError};
use tool_node::{MAX_UNPACKED_BYTES, Version};

use super::{Tools, ToolsError, locked, off_the_runtime, write};
use crate::{app_node::ToolRecord, links::MAX_ZIP_BYTES};

/// How long installing waits for the author's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

impl Tools {
    /// Checks a tool's zip before it is installed: its rules must keep the
    /// scenarios it comes with. One that is nobody's yet will become this
    /// device's own. One that is someone's must be a version its author
    /// published, which its network says. Gives the id of the tool if it is
    /// installed already.
    pub async fn check(&self, zip: Vec<u8>) -> Result<Result<Tool, String>, ToolsError> {
        let tool = off_the_runtime(move || {
            let tool = ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?;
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
            self.blobs.shared().clone(),
            Arc::new(self.sharing.clone()),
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

    /// Writes the tool's files and its record; gives its id. One `joining`
    /// someone's tool is shared already. Any other is this device's own and
    /// new: it is published as its first version, and not shared until this
    /// person shares it. Whoever calls holds the tool's changes.
    pub(super) async fn add(&self, tool: Arc<Tool>, joining: bool) -> Result<String, ToolsError> {
        let bundle_hash = if joining {
            let zip = tool.bundle().to_zip()?;
            self.blobs.put(&zip).await?;
            BundleHash::of(&zip)
        } else {
            self.publish(&tool, &tool, false, None).await?
        };
        let tool_id = write(&self.files, &tool)?;
        let network_id = tool.network_id();
        locked(&self.compiled).insert(tool_id.clone(), tool);
        self.save_record(ToolRecord {
            network_id,
            bundle_hash,
            shared: joining,
        })
        .await?;
        Ok(tool_id)
    }

    /// Publishes `next` as the newest version of the tool this device runs
    /// as `running`, in its network, saying which change request it takes
    /// in if it does; gives the hash of its zip.
    async fn publish(
        &self,
        running: &Arc<Tool>,
        next: &Arc<Tool>,
        shared: bool,
        accepts: Option<&str>,
    ) -> Result<BundleHash, ToolsError> {
        let zip = next.bundle().to_zip()?;
        let version = Version {
            hash: String::new(),
            bundle: BundleHash::of(&zip),
            rules: next.rules_hash(),
            accepts: accepts.map(str::to_string),
        };
        self.with_node(running.clone(), async |node| {
            // Checked before anything leaves the device, and the zip is where
            // others fetch it before the version that pins it reaches them.
            node.store().prepare_version(&node.author(), &version)?;
            self.blobs.put(&zip).await?;
            if shared {
                self.sharing.share(zip).await?;
            }
            node.publish_version(version.bundle, version.rules, accepts)
                .await?;
            Ok::<_, ToolsError>(version.bundle)
        })
        .await?
    }

    /// Hands the tool's zip to the mailbox; gives the hash a link names it
    /// by. From then on its newer versions go there too, for those who have
    /// it to fetch.
    pub async fn share(&self, tool_id: &str) -> Result<BundleHash, ToolsError> {
        let record = self.record(tool_id)?;
        let zip = self
            .blobs
            .read(record.bundle_hash)
            .await
            .ok_or(ToolsError::NoZip)?;
        let hash = self.sharing.share(zip).await?;
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        if !record.shared {
            self.save_record(ToolRecord {
                shared: true,
                ..record
            })
            .await?;
        }
        Ok(hash)
    }

    /// Publishes `next`, built on the version this device runs as `running`
    /// and recorded as `record`, as the tool's newest version, as its author,
    /// and moves to it; gives the hash of its zip. `accepts` names the change
    /// request it comes from, if it does. Whoever calls holds the tool's
    /// changes.
    pub(super) async fn publish_next(
        &self,
        record: ToolRecord,
        running: &Arc<Tool>,
        next: Arc<Tool>,
        accepts: Option<&str>,
    ) -> Result<BundleHash, ToolsError> {
        // Those who have the tool fetch it from the mailbox.
        let shared = record.shared && self.mailbox_url.is_some();
        let bundle_hash = self.publish(running, &next, shared, accepts).await?;
        self.move_to(record, next, bundle_hash).await?;
        Ok(bundle_hash)
    }

    /// Makes the tool run another zip, which this device keeps already, and
    /// lets go of the one it ran. Whoever calls holds the tool's changes.
    pub(super) async fn move_to(
        &self,
        record: ToolRecord,
        tool: Arc<Tool>,
        bundle_hash: BundleHash,
    ) -> Result<(), ToolsError> {
        self.replace_files(&record.tool_id(), tool)?;
        let previous = record.bundle_hash;
        self.save_record(ToolRecord {
            bundle_hash,
            ..record
        })
        .await?;
        if previous != bundle_hash {
            self.blobs.forget(previous).await?;
        }
        Ok(())
    }
}

/// These files as the version after `current`, the tool that runs the zip
/// `running`: compiled, with the zip that names them. Refused if it is that
/// zip again.
pub(super) async fn next_version(
    files: ToolBundle,
    current: &Tool,
    running: BundleHash,
) -> Result<(Arc<Tool>, Vec<u8>), ToolsError> {
    let next = files.as_version_after(current);
    let next = Arc::new(off_the_runtime(move || Ok(next.compile()?)).await?);
    let zip = next.bundle().to_zip()?;
    if zip.len() as u64 > MAX_ZIP_BYTES {
        return Err(ToolsError::Refused(format!(
            "the tool is larger than {MAX_ZIP_BYTES} bytes"
        )));
    }
    if BundleHash::of(&zip) == running {
        return Err(ToolsError::Refused("nothing changed".to_string()));
    }
    Ok((next, zip))
}

#[cfg(test)]
mod tests;
