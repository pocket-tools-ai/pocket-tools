//! Tools as their owners version them. Making a tool makes this device its
//! owner and publishes its first version; installing someone's tool checks
//! that its owner published exactly that bundle; an owner publishes newer
//! versions, and every device that has the tool moves to them on its own,
//! after checking each one.
//!
//! A version never moves or rewrites data: the tool's network stays the
//! same, every operation is still judged by the rules of the version it was
//! written under, and each bundle carries the rules of the versions before
//! it. So the worst a version can do is read old data badly, which the next
//! one can put right.

use std::{collections::HashSet, sync::Arc, time::Duration};

use tool::{Identity, Tool, ToolBundle};
use tool_node::{ToolNode, Version};

use super::{Tools, ToolsError, locked, off_the_runtime, write};
use crate::{app_node::ToolRecord, links::MAX_ZIP_BYTES};

/// How long installing waits for the owner's versions to arrive.
const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);
/// What a fetched zip may unpack to, so a version can't fill the device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

/// A tool from a link or a file, checked, waiting for the person to agree to
/// install it.
pub struct PendingInstall {
    pub tool: Tool,
}

/// A newer version, fetched and checked, for its tool to move to.
pub(super) struct ReadyUpdate {
    tool: Arc<Tool>,
    bundle_hash: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    UpToDate,
    /// The tool now runs the bundle with this hash.
    Updated(String),
    /// Fetched and checked: the tool moves to it when it is closed.
    Ready(String),
    /// Could not be fetched for now; tried again when something arrives or
    /// the tool is opened.
    Later(String),
    /// Not a version this device can move to: it stays on the one it has.
    Refused(String),
}

fn hex(hash: blake3::Hash) -> String {
    hash.to_hex().to_string()
}

impl Tools {
    /// Checks a tool's zip before it is installed. One that is nobody's yet
    /// will become this device's own. One that is someone's must be a
    /// version its owner published: this device joins the tool's network and
    /// waits for the owner's versions to say so. Gives the id of the tool if
    /// it is installed already.
    pub async fn check(&self, zip: Vec<u8>) -> Result<Result<PendingInstall, String>, ToolsError> {
        let tool =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?))
                .await?;
        if tool.identity().is_none() {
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
        let bundle_hash = tool.bundle().hash()?;
        let tool = Arc::new(tool);
        let holder = format!("checking:{network}");
        let node = self.open_as(&holder, tool.clone()).await?;
        let published = until_published(&node, &bundle_hash).await;
        self.release(&holder).await;
        if !published {
            return Err(ToolsError::Refused(
                "this tool could not be checked: its owner's versions have not arrived, or this is not one of them"
                    .to_string(),
            ));
        }
        Ok(Ok(PendingInstall {
            tool: Arc::unwrap_or_clone(tool),
        }))
    }

    /// The person did not want the tool after all: what checking it brought
    /// from its network goes, unless a tool on this device lives there.
    pub async fn discard(&self, pending: PendingInstall) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        let network = hex(pending.tool.network_id());
        if pending.tool.identity().is_none()
            || self
                .recorded()
                .iter()
                .any(|record| record.network_id == network)
        {
            return Ok(());
        }
        self.closed(&network).await;
        let dir = self.files.network_dir(&network)?;
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    /// Installs a checked tool; gives its id. One that was nobody's becomes
    /// this device's: it gets its identity, and its first version is
    /// published.
    pub async fn install(&self, pending: PendingInstall) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let joining = pending.tool.identity().is_some();
        let tool = if joining {
            pending.tool
        } else {
            let identity = Identity {
                owner: self.me()?,
                nonce: uuid::Uuid::new_v4().simple().to_string(),
            };
            let bundle = pending.tool.bundle().owned_as(&identity)?;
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
        let bundle_hash = self.blobs.put(&tool.bundle().to_zip()?).await?;
        let tool_id = write(&self.files, &tool)?;
        locked(&self.compiled).insert(tool_id.clone(), tool.clone());
        if !joining && let Err(error) = self.publish(&tool_id, &tool, &bundle_hash).await {
            let _ = std::fs::remove_dir_all(super::tool_dir(&self.files, &tool_id)?);
            locked(&self.compiled).remove(&tool_id);
            return Err(error);
        }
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

    /// Publishes, in the tool's network, the version that pins this bundle.
    async fn publish(
        &self,
        tool_id: &str,
        tool: &Arc<Tool>,
        bundle_hash: &str,
    ) -> Result<String, ToolsError> {
        let holder = format!("publishing:{tool_id}");
        let node = self.open_as(&holder, tool.clone()).await?;
        let version = node
            .publish_version(bundle_hash, &hex(tool.rules_hash()))
            .await;
        self.release(&holder).await;
        Ok(version?)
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

    /// Publishes these files as the tool's newest version, as its owner, and
    /// moves to it; gives the version's hash. The files keep the tool's
    /// identity and carry the rules of every version before.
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
        let owner = current.identity().map(|identity| identity.owner);
        if owner != Some(self.me()?) {
            return Err(ToolsError::Refused(
                "only the tool's owner publishes its versions".to_string(),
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
        let bundle_hash = self.blobs.put(&zip).await?;
        if bundle_hash == record.bundle_hash {
            return Err(ToolsError::Refused("nothing changed".to_string()));
        }
        // Those who have the tool fetch it from the mailbox.
        if record.shared && self.mailbox_url.is_some() {
            self.sharing.share(zip).await?;
        }
        self.release(tool_id).await;
        let version = self.publish(tool_id, &next, &bundle_hash).await?;
        self.replace_files(tool_id, next)?;
        self.move_record(record, bundle_hash).await?;
        Ok(version)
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

    /// Looks at the versions the owner published and, if the newest is not
    /// the one this device runs, fetches it and checks it: it must be the
    /// zip the version names, the same tool, with the rules the version
    /// names, and carry the rules of every version before it. A tool that is
    /// open moves to it once closed.
    pub async fn check_for_update(&self, tool_id: &str) -> Result<UpdateOutcome, ToolsError> {
        let Some(record) = self.record(tool_id) else {
            return Ok(UpdateOutcome::UpToDate);
        };
        let ready = locked(&self.ready_updates)
            .get(tool_id)
            .map(|ready| ready.bundle_hash.clone());
        if let Some(ready) = ready {
            let _changing = self.changing.lock().await;
            if self.is_open(tool_id).await {
                return Ok(UpdateOutcome::Ready(ready));
            }
            self.take_ready_update(tool_id).await?;
            return Ok(UpdateOutcome::Updated(ready));
        }
        // The versions arrive while the tool's network runs.
        let Ok(node) = self.node(tool_id).await else {
            return Ok(UpdateOutcome::UpToDate);
        };
        let versions = node.store().versions()?;
        let Some(newest) = versions.last() else {
            return Ok(UpdateOutcome::UpToDate);
        };
        if newest.bundle == record.bundle_hash {
            return Ok(UpdateOutcome::UpToDate);
        }
        if locked(&self.refused_versions).contains(&newest.hash) {
            return Ok(UpdateOutcome::Refused("it was refused before".to_string()));
        }
        let current = self.get(tool_id).await?;
        let tool = match self.fetch(&newest.bundle).await {
            Ok(tool) => tool,
            // The mailbox may not have it, for now or for good: not the
            // owner's doing, so nothing is held against the version.
            Err(error) => return Ok(UpdateOutcome::Later(error.to_string())),
        };
        if let Err(reason) = sound_version(&tool, &current, newest, &versions) {
            log::warn!("Version {} of {tool_id} is refused: {reason}", newest.hash);
            locked(&self.refused_versions).insert(newest.hash.clone());
            return Ok(UpdateOutcome::Refused(reason));
        }
        locked(&self.ready_updates).insert(
            tool_id.to_string(),
            ReadyUpdate {
                tool: Arc::new(tool),
                bundle_hash: newest.bundle.clone(),
            },
        );
        (self.announce_update)(tool_id);
        Ok(UpdateOutcome::Ready(newest.bundle.clone()))
    }

    /// The tool a version's zip makes, fetched and kept on this device.
    async fn fetch(&self, bundle_hash: &str) -> Result<Tool, ToolsError> {
        let zip = self.sharing.fetch(bundle_hash).await?;
        let tool =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?))
                .await?;
        // Whoever the zip came from, it must be the one named.
        let zip = tool.bundle().to_zip()?;
        if hex(blake3::hash(&zip)) != bundle_hash {
            return Err(ToolsError::Refused(
                "the zip that arrived is not the one the version names".to_string(),
            ));
        }
        self.blobs.put(&zip).await?;
        Ok(tool)
    }

    /// Moves a closed tool to the newer version that was fetched and checked
    /// for it, if one was. Whoever calls holds the tool's changes.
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

    /// Looks for a newer version each time one of the owner's arrives, for as
    /// long as the tool is open.
    pub(super) fn watch_versions(&self, tool_id: &str, node: &ToolNode) {
        let tools = self.clone();
        let id = tool_id.to_string();
        let versions = node.store().watch_versions();
        let watcher = tokio::spawn(async move {
            use futures::StreamExt;
            let mut versions = std::pin::pin!(versions);
            while versions.next().await.is_some() {
                match tools.check_for_update(&id).await {
                    Ok(UpdateOutcome::Later(reason)) => {
                        log::info!("{id} will update later: {reason}");
                    }
                    Ok(_) => {}
                    Err(error) => log::error!("Could not update {id}: {error}"),
                }
            }
        });
        if let Some(previous) = locked(&self.watchers).insert(tool_id.to_string(), watcher) {
            previous.abort();
        }
    }
}

/// Whether the owner published the bundle with this hash, once their
/// versions have arrived.
async fn until_published(node: &ToolNode, bundle_hash: &str) -> bool {
    tokio::time::timeout(VERSIONS_TIMEOUT, async {
        loop {
            let published = node
                .store()
                .versions()
                .is_ok_and(|versions| versions.iter().any(|version| version.bundle == bundle_hash));
            if published {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .is_ok()
}

/// Why a device that runs `current` can't move to `tool`, the bundle the
/// version `newest` pins, if it can't.
fn sound_version(
    tool: &Tool,
    current: &Tool,
    newest: &Version,
    versions: &[Version],
) -> Result<(), String> {
    if tool.identity() != current.identity() {
        return Err("its bundle is another tool's".to_string());
    }
    if hex(tool.rules_hash()) != newest.rules {
        return Err("its rules are not the ones it names".to_string());
    }
    // Everything written so far keeps the rules it is judged by.
    let earlier: HashSet<&str> = versions
        .iter()
        .map(|version| version.rules.as_str())
        .collect();
    if earlier.iter().any(|rules| tool.rules(rules).is_none()) || !tool.carries_rules_of(current) {
        return Err("it does not carry the rules of the versions before it".to_string());
    }
    Ok(())
}
