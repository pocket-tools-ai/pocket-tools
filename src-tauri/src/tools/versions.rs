//! This device's part in a tool's versions. Making a tool makes this device
//! its author and publishes its first version; installing someone's tool
//! checks that its author published exactly that bundle; an author publishes
//! newer versions, and a tool moves to the newer one its node has ready once
//! it is closed.
//!
//! What a version is, and what makes one sound, is the tool's node's to
//! say. Here are the tool's files on this device, its record in the personal
//! space, and whether it is open.

use std::{sync::Arc, time::Duration};

use tool::{Tool, ToolBundle};
use tool_node::{MAX_UNPACKED_BYTES, ToolNode, Update};

use super::{Tools, ToolsError, locked, off_the_runtime, write};
use crate::{app_node::ToolRecord, blobs::Blobs, links::MAX_ZIP_BYTES, sharing::Sharing};

/// How long installing waits for the author's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// A tool from a link or a file, checked, waiting for the person to agree to
/// install it.
pub struct PendingInstall {
    pub tool: Tool,
}

/// A newer version its node fetched and checked, for the tool to move to.
pub(super) struct ReadyUpdate {
    tool: Arc<Tool>,
    bundle_hash: String,
}

/// The zips of tools' versions: kept in this device's blobs, and exchanged
/// through the mailbox.
pub(super) struct AppBundles {
    pub(super) blobs: Blobs,
    pub(super) sharing: Sharing,
}

#[tool_node::async_trait]
impl tool_node::Bundles for AppBundles {
    async fn keep(&self, zip: &[u8]) -> Result<String, String> {
        self.blobs.put(zip).await.map_err(|error| error.to_string())
    }

    async fn share(&self, zip: Vec<u8>) -> Result<(), String> {
        let shared = self.sharing.share(zip).await;
        shared.map(|_| ()).map_err(|error| error.to_string())
    }

    async fn fetch(&self, hash: &str) -> Result<Vec<u8>, String> {
        let zip = self.sharing.fetch(hash).await;
        let zip = zip.map_err(|error| error.to_string())?;
        // Kept from now on: the tool is about to run it.
        self.blobs
            .put(&zip)
            .await
            .map_err(|error| error.to_string())?;
        Ok(zip)
    }
}

fn hex(hash: blake3::Hash) -> String {
    hash.to_hex().to_string()
}

impl Tools {
    /// Checks a tool's zip before it is installed. One that is nobody's yet
    /// will become this device's own. One that is someone's must be a
    /// version its author published, which its network says. Gives the id
    /// of the tool if it is installed already.
    pub async fn check(&self, zip: Vec<u8>) -> Result<Result<PendingInstall, String>, ToolsError> {
        let tool =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?))
                .await?;
        if tool.origin().is_none() {
            return Ok(Ok(PendingInstall { tool }));
        }
        let network = hex(tool.network_id());
        if let Some(installed) = self
            .recorded()
            .into_iter()
            .find(|record| record.network_id == network)
        {
            return Ok(Err(installed.tool_id));
        }
        let tool = Arc::new(tool);
        // Somewhere of its own, gone once the answer is known: nothing of a
        // tool that was only looked at stays on the device.
        let scratch = format!("checking-{}", uuid::Uuid::new_v4().simple());
        let published = tool_node::published_by_its_author(
            tool.clone(),
            self.files.credentials()?,
            self.bundles.clone(),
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
        Ok(Ok(PendingInstall {
            tool: Arc::unwrap_or_clone(tool),
        }))
    }

    /// Installs a checked tool; gives its id. One that was nobody's becomes
    /// this device's: it gets its origin, which the tool is named after
    /// from then on, and it is published as its first version.
    pub async fn install(&self, pending: PendingInstall) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let joining = pending.tool.origin().is_some();
        let tool = if joining {
            pending.tool
        } else {
            let nonce = uuid::Uuid::new_v4().simple().to_string();
            let bundle = pending.tool.bundle().made_by(&self.me()?, &nonce);
            off_the_runtime(move || Ok(bundle.compile()?)).await?
        };
        let network_id = hex(tool.network_id());
        if let Some(installed) = self
            .recorded()
            .into_iter()
            .find(|record| record.network_id == network_id)
        {
            return Ok(installed.tool_id);
        }
        let tool = Arc::new(tool);
        let bundle_hash = if joining {
            self.blobs.put(&tool.bundle().to_zip()?).await?
        } else {
            self.publish(&tool, &tool, false).await?
        };
        let tool_id = write(&self.files, &tool)?;
        locked(&self.compiled).insert(tool_id.clone(), tool);
        self.save_record(ToolRecord {
            tool_id: tool_id.clone(),
            bundle_hash,
            network_id,
            // Installed from someone, it is shared already.
            shared: joining,
        })
        .await?;
        Ok(tool_id)
    }

    /// Publishes `next` as the newest version of the tool this device runs
    /// as `running`, in its network; gives the hash of its zip.
    async fn publish(
        &self,
        running: &Arc<Tool>,
        next: &Arc<Tool>,
        shared: bool,
    ) -> Result<String, ToolsError> {
        let published = self
            .with_node(running.clone(), async |node| {
                node.publish_bundle(next, shared).await
            })
            .await?;
        Ok(published?)
    }

    /// Hands the zip the tool runs to the mailbox; gives the hash a link
    /// names it by. From then on its newer versions go there too, for those
    /// who have it to fetch.
    pub async fn share(&self, tool_id: &str) -> Result<String, ToolsError> {
        let zip = self.zip(tool_id).await?;
        let hash = self.sharing.share(zip).await?;
        let _changing = self.changing.lock().await;
        if let Some(record) = self.record(tool_id)
            && !record.shared
        {
            self.save_record(ToolRecord {
                shared: true,
                ..record
            })
            .await?;
        }
        Ok(hash)
    }

    /// Publishes these files as the tool's newest version, as its author, and
    /// moves to it; gives the hash of its zip. The files keep the tool's
    /// origin and carry the rules of every version before.
    pub async fn publish_version(
        &self,
        tool_id: &str,
        files: ToolBundle,
    ) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let current = self.get(tool_id).await?;
        let author = current.origin().map(|origin| origin.author.clone());
        if author != Some(self.me()?) {
            return Err(ToolsError::Refused(
                "only the tool's author publishes its versions".to_string(),
            ));
        }
        let next = files.as_version_after(&current)?;
        let next = Arc::new(off_the_runtime(move || Ok(next.compile()?)).await?);
        let zip = next.bundle().to_zip()?;
        if zip.len() as u64 > MAX_ZIP_BYTES {
            return Err(ToolsError::Refused(format!(
                "the tool is larger than {MAX_ZIP_BYTES} bytes"
            )));
        }
        if hex(blake3::hash(&zip)) == record.bundle_hash {
            return Err(ToolsError::Refused("nothing changed".to_string()));
        }
        // Those who have the tool fetch it from the mailbox.
        let shared = record.shared && self.mailbox_url.is_some();
        let bundle_hash = self.publish(&current, &next, shared).await?;
        self.release(tool_id).await;
        self.replace_files(tool_id, next)?;
        self.move_record(record, bundle_hash.clone()).await?;
        Ok(bundle_hash)
    }

    /// Records that the tool runs another zip, and lets go of the one it ran
    /// if no other tool does.
    async fn move_record(&self, record: ToolRecord, bundle_hash: String) -> Result<(), ToolsError> {
        let previous = record.bundle_hash.clone();
        self.save_record(ToolRecord {
            bundle_hash,
            ..record
        })
        .await?;
        if !self
            .recorded()
            .iter()
            .any(|other| other.bundle_hash == previous)
        {
            self.blobs.forget(&previous).await?;
        }
        Ok(())
    }

    /// Has the tool's node look for newer versions while the tool is open.
    /// One that is ready waits here for the tool to close, and the person is
    /// told.
    pub(super) async fn watch_updates(&self, tool_id: &str, node: &Arc<ToolNode>) {
        let Some(record) = self.record(tool_id) else {
            return;
        };
        let ready_updates = self.ready_updates.clone();
        let announce = self.announce_update.clone();
        let id = tool_id.to_string();
        node.watch_updates(record.bundle_hash, move |update| match update {
            Update::Ready { tool, bundle } => {
                let ready = ReadyUpdate {
                    tool,
                    bundle_hash: bundle,
                };
                locked(&ready_updates).insert(id.clone(), ready);
                announce(&id);
            }
            Update::Refused(reason) => {
                log::warn!("The newest version of {id} is refused: {reason}");
            }
            Update::UpToDate | Update::Later(_) => {}
        })
        .await;
    }

    /// Moves a closed tool to the newer version that was ready for it, if
    /// one was. Whoever calls holds the tool's changes.
    pub(super) async fn take_ready_update(&self, tool_id: &str) -> Result<(), ToolsError> {
        let Some(ready) = locked(&self.ready_updates).remove(tool_id) else {
            return Ok(());
        };
        let Some(record) = self.record(tool_id) else {
            return Ok(());
        };
        self.replace_files(tool_id, ready.tool)?;
        self.move_record(record, ready.bundle_hash).await
    }
}

#[cfg(test)]
mod tests;
