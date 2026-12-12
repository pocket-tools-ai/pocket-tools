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
use tool_node::{MAX_UNPACKED_BYTES, ToolNode, Update, Version};

use super::{Tools, ToolsError, locked, off_the_runtime, write};
use crate::{app_node::ToolRecord, links::MAX_ZIP_BYTES, sharing::Sharing};

/// How long installing waits for the author's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// A newer version its node fetched and checked, for the tool to move to.
pub(super) struct ReadyUpdate {
    tool: Arc<Tool>,
    bundle_hash: String,
    /// The author's zip it is an edit of, if it is this person's own edit.
    edited_from: Option<String>,
}

/// The zips of tools' versions, fetched through the mailbox.
pub(super) struct AppBundles {
    pub(super) sharing: Sharing,
}

#[tool_node::async_trait]
impl tool_node::Bundles for AppBundles {
    async fn fetch(&self, hash: &str) -> Result<Vec<u8>, String> {
        let zip = self.sharing.fetch(hash).await;
        zip.map_err(|error| error.to_string())
    }
}

pub(super) fn hex(hash: blake3::Hash) -> String {
    hash.to_hex().to_string()
}

impl Tools {
    /// Checks a tool's zip before it is installed. One that is nobody's yet
    /// will become this device's own. One that is someone's must be a
    /// version its author published, which its network says. Gives the id
    /// of the tool if it is installed already.
    pub async fn check(&self, zip: Vec<u8>) -> Result<Result<Tool, String>, ToolsError> {
        let tool =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?))
                .await?;
        if tool.origin().is_none() {
            return Ok(Ok(tool));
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
        Ok(Ok(Arc::unwrap_or_clone(tool)))
    }

    /// Installs a checked tool; gives its id. One that was nobody's becomes
    /// this device's: it gets its origin, which the tool is named after
    /// from then on, and it is published as its first version.
    pub async fn install(&self, checked: Tool) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let joining = checked.origin().is_some();
        let tool = if joining {
            checked
        } else {
            let nonce = uuid::Uuid::new_v4().simple().to_string();
            let bundle = checked.bundle().made_by(&self.me()?, &nonce);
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
            self.publish(&tool, &tool, false, None).await?
        };
        let tool_id = write(&self.files, &tool)?;
        locked(&self.compiled).insert(tool_id.clone(), tool);
        self.save_record(ToolRecord {
            tool_id: tool_id.clone(),
            bundle_hash,
            network_id,
            // Installed from someone, it is shared already.
            shared: joining,
            edited_from: None,
        })
        .await?;
        Ok(tool_id)
    }

    /// Publishes `next` as the newest version of the tool this device runs
    /// as `running`, in its network, saying which change request it takes
    /// in if it does; gives the hash of its zip.
    pub(super) async fn publish(
        &self,
        running: &Arc<Tool>,
        next: &Arc<Tool>,
        shared: bool,
        accepts: Option<&str>,
    ) -> Result<String, ToolsError> {
        let zip = next.bundle().to_zip()?;
        let version = Version {
            hash: String::new(),
            bundle: hex(blake3::hash(&zip)),
            rules: next.rules_hash().to_string(),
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
            node.publish_version_accepting(&version.bundle, &version.rules, accepts)
                .await?;
            Ok::<_, ToolsError>(version.bundle)
        })
        .await?
    }

    /// Hands the tool's zip to the mailbox; gives the hash a link names it
    /// by. From then on its newer versions go there too, for those who have
    /// it to fetch. It is the author's version that is shared: this person's
    /// own edit of its look is not something anyone can install.
    pub async fn share(&self, tool_id: &str) -> Result<String, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let official = record.edited_from.as_ref().unwrap_or(&record.bundle_hash);
        let zip = self.blobs.read(official).await.ok_or(ToolsError::NoZip)?;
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
    /// origin and carry the rules of every version before. `accepts` names
    /// the change request these files come from, if they do. Whoever calls
    /// holds the tool's changes.
    pub(super) async fn publish_next(
        &self,
        tool_id: &str,
        files: ToolBundle,
        accepts: Option<&str>,
    ) -> Result<String, ToolsError> {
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
        let (next, zip) = next_version(files, &current).await?;
        if hex(blake3::hash(&zip)) == record.bundle_hash {
            return Err(ToolsError::Refused("nothing changed".to_string()));
        }
        // Those who have the tool fetch it from the mailbox.
        let shared = record.shared && self.mailbox_url.is_some();
        let bundle_hash = self.publish(&current, &next, shared, accepts).await?;
        self.move_to(record, next, bundle_hash.clone(), None)
            .await?;
        Ok(bundle_hash)
    }

    /// Makes the tool run another zip, which this device keeps already: now
    /// if the tool is closed, once it closes if it is open, and then the
    /// person is offered to reload it. `edited_from` is the author's zip it
    /// is this person's own edit of, if it is one. Whoever calls holds the
    /// tool's changes.
    pub(super) async fn move_to(
        &self,
        record: ToolRecord,
        tool: Arc<Tool>,
        bundle_hash: String,
        edited_from: Option<String>,
    ) -> Result<(), ToolsError> {
        let tool_id = record.tool_id.clone();
        if self.is_open(&tool_id).await {
            let ready = ReadyUpdate {
                tool,
                bundle_hash,
                edited_from,
            };
            locked(&self.ready_updates).insert(tool_id.clone(), ready);
            (self.announce_update)(&tool_id);
            return Ok(());
        }
        self.replace_files(&tool_id, tool)?;
        self.move_record(record, bundle_hash, edited_from).await
    }

    /// Records the zip the tool runs now, and lets go of the ones it ran or
    /// was an edit of, unless it still does: no two tools share a zip.
    async fn move_record(
        &self,
        record: ToolRecord,
        bundle_hash: String,
        edited_from: Option<String>,
    ) -> Result<(), ToolsError> {
        let before = [Some(record.bundle_hash.clone()), record.edited_from.clone()];
        let now = [Some(bundle_hash.clone()), edited_from.clone()];
        self.save_record(ToolRecord {
            bundle_hash,
            edited_from,
            ..record
        })
        .await?;
        for previous in before
            .into_iter()
            .filter(|zip| !now.contains(zip))
            .flatten()
        {
            self.blobs.forget(&previous).await?;
        }
        Ok(())
    }

    /// Has the tool's node look for newer versions while the tool is open.
    /// One that is ready waits here for the tool to close, and the person is
    /// told. This person's own edit of the look gives way to the author's
    /// next version, which is told from the one the edit was made on.
    pub(super) async fn watch_updates(&self, tool_id: &str, node: &Arc<ToolNode>) {
        let Some(record) = self.record(tool_id) else {
            return;
        };
        let running = record.bundle_hash;
        let official = record.edited_from.unwrap_or_else(|| running.clone());
        let ready_updates = self.ready_updates.clone();
        let announce = self.announce_update.clone();
        let id = tool_id.to_string();
        node.watch_updates(official, move |update| match update {
            Update::Ready { tool, bundle } => {
                // The author took this person's edit in as it was: the
                // tool already looks like it, so there is nothing to tell.
                let nothing_to_see = bundle == running;
                let ready = ReadyUpdate {
                    tool,
                    bundle_hash: bundle,
                    edited_from: None,
                };
                locked(&ready_updates).insert(id.clone(), ready);
                if !nothing_to_see {
                    announce(&id);
                }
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
        // Kept from now on: the tool runs it.
        self.blobs.put(&ready.tool.bundle().to_zip()?).await?;
        self.replace_files(tool_id, ready.tool)?;
        self.move_record(record, ready.bundle_hash, ready.edited_from)
            .await
    }
}

/// These files as the version after `current`, compiled, with the zip that
/// names it.
pub(super) async fn next_version(
    files: ToolBundle,
    current: &Arc<Tool>,
) -> Result<(Arc<Tool>, Vec<u8>), ToolsError> {
    let next = files.as_version_after(current);
    let next = Arc::new(off_the_runtime(move || Ok(next.compile()?)).await?);
    let zip = next.bundle().to_zip()?;
    if zip.len() as u64 > MAX_ZIP_BYTES {
        return Err(ToolsError::Refused(format!(
            "the tool is larger than {MAX_ZIP_BYTES} bytes"
        )));
    }
    Ok((next, zip))
}

#[cfg(test)]
mod tests;
