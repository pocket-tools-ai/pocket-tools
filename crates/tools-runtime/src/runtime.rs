mod bridged_calls;
mod change_requests;
mod changes;
mod editing;
mod identity;
mod microphone;
mod networks;
mod shared_bundles;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
};

use serde::Serialize;
use tool::{Author, BlobHash, BundleError, Manifest, NetworkId, Tool, ToolError};
use tool_node::{Blobs, KnownVersions, RelayUrl, Relays, ShownBlob, ToolNodeError, VersionRefusal};

pub use bridged_calls::{
    AllowedForNow, BridgedCallError, BridgedCallPermissions, CallTargets, CallingTool,
    DecisionNeeded, UndecidedCall,
};
pub use change_requests::VersionInfo;
pub use changes::{ToolsChange, ToolsSnapshot};
pub use editing::DataCopy;
pub use identity::{AvatarChange, IdentityPermission};
pub use networks::{ToolEvent, ToolEventKind};
pub use shared_bundles::FetchSharedBundleError;
pub use versions::{PublishedCheck, PublishedTool};

use crate::{
    data_folder::DataFolder,
    personal_space::{Permission, PersonalOp, PersonalSpace, PersonalSpaceError, ToolRecord},
};
use networks::Networks;

#[derive(thiserror::Error, Debug)]
pub enum ToolsRuntimeError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(NetworkId),
    #[error("tool {0} is not open")]
    NotOpen(NetworkId),
    #[error("the bundle this tool runs is not on this device")]
    NoBundle,
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    PersonalSpace(#[from] PersonalSpaceError),
    #[error(transparent)]
    Sharing(#[from] FetchSharedBundleError),
    #[error(transparent)]
    ToolNode(ToolNodeError),
    #[error(transparent)]
    Store(#[from] tool_store::StoreError),
}

impl From<ToolNodeError> for ToolsRuntimeError {
    fn from(error: ToolNodeError) -> Self {
        match error {
            ToolNodeError::Version(VersionRefusal::NotATool(error)) => error.into(),
            ToolNodeError::Version(refusal) => ToolsRuntimeError::Refused(refusal.to_string()),
            error => ToolsRuntimeError::ToolNode(error),
        }
    }
}

/// The tools on this device: the bundles they run, each compiled once, and the
/// record of them in the personal space.
/// Cheap to clone: every clone is the same runtime.
#[derive(Clone)]
pub struct ToolsRuntime {
    data_folder: DataFolder,
    blobs: Blobs,
    personal_space: Arc<PersonalSpace>,
    relays: Option<Relays>,
    iroh_relay: Option<RelayUrl>,
    networks: Arc<Networks>,
    tool_events: tokio::sync::mpsc::UnboundedSender<ToolEvent>,
    compiled: Arc<Mutex<HashMap<NetworkId, Arc<Tool>>>>,
    /// One change to a tool's files or record at a time.
    changing: Arc<tokio::sync::Mutex<()>>,
    /// The versions and change requests this device knows of for each tool,
    /// also while its network is closed.
    known_versions: Arc<tokio::sync::watch::Sender<HashMap<NetworkId, KnownVersions>>>,
    catching_up: Arc<AtomicBool>,
    /// Told each time a tool's node has closed: the topics it follows may
    /// have changed while it ran.
    nodes_closed: Arc<tokio::sync::watch::Sender<()>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledTool {
    pub id: NetworkId,
    /// None when its files no longer make a tool: it is still listed, so
    /// that it can be deleted.
    pub manifest: Option<Manifest>,
    /// What it runs, until it moves to another version.
    pub bundle: tool::BundleHash,
    pub is_identity_tool: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub id: NetworkId,
    /// None when its files no longer make a tool.
    pub manifest: Option<Manifest>,
    /// This device made the tool: it answers change requests, and asks for
    /// none.
    pub is_author: bool,
    /// None until the tool asks for it and the person decides.
    pub microphone_permission: Option<Permission>,
}

impl ToolsRuntime {
    /// The tools whose data is in `data_folder`, and what the networks of the
    /// open ones say from now on, for whoever shows them. They sync and are
    /// shared through `relays`, and their nodes reach each other over the
    /// internet at `iroh_relay`. Only one may have the same folder open.
    pub async fn open_in(
        data_folder: DataFolder,
        relays: Option<Relays>,
        iroh_relay: Option<RelayUrl>,
    ) -> Result<(Self, tokio::sync::mpsc::UnboundedReceiver<ToolEvent>), ToolsRuntimeError> {
        let personal_space = PersonalSpace::open(
            data_folder.credentials()?,
            &data_folder.personal_space_dir()?,
        )
        .await?;
        let blobs = Blobs::open(&data_folder.blob_store_dir()).await?;
        // Without a limit: nothing an open tool's network says is dropped
        // on its way to whoever shows it, who only hands it on.
        let (sending, tool_events) = tokio::sync::mpsc::unbounded_channel();
        let runtime = ToolsRuntime {
            data_folder,
            blobs,
            personal_space: Arc::new(personal_space),
            relays,
            iroh_relay,
            networks: Arc::default(),
            tool_events: sending,
            compiled: Arc::default(),
            changing: Arc::default(),
            known_versions: Arc::new(tokio::sync::watch::Sender::new(HashMap::new())),
            catching_up: Arc::default(),
            nodes_closed: Arc::new(tokio::sync::watch::Sender::new(())),
        };
        Ok((runtime, tool_events))
    }

    /// As the program ends: lets every network go, waiting a little while
    /// for what was written in them to be delivered.
    pub async fn shut_down(&self) {
        self.close_all().await;
        self.personal_space.close().await;
    }

    pub async fn get(&self, tool_id: NetworkId) -> Result<Arc<Tool>, ToolsRuntimeError> {
        if let Some(tool) = locked(&self.compiled).get(&tool_id) {
            return Ok(tool.clone());
        }
        let bundle = self.bundle(tool_id).await?;
        // Compiling a tool loads each of its scripts: off the async threads, and
        // without holding up every other tool meanwhile.
        let tool = Arc::new(run_blocking(move || Ok(bundle.compile()?)).await?);
        locked(&self.compiled).insert(tool_id, tool.clone());
        Ok(tool)
    }

    /// The person's tools but `tool_id`, and but those whose files no longer
    /// make a tool.
    pub async fn tools_other_than(&self, tool_id: NetworkId) -> Vec<Arc<Tool>> {
        let mut other_tools = Vec::new();
        for record in self.tool_records() {
            if record.network_id != tool_id {
                other_tools.extend(self.get(record.network_id).await.ok());
            }
        }
        other_tools
    }

    /// Removes the tool from this device, with its data and every blob it
    /// kept, but for those something else keeps.
    pub async fn uninstall(&self, tool_id: NetworkId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        if self.identity_tool_id() == Some(tool_id) {
            return Err(ToolsRuntimeError::Refused(
                "the app needs the identity tool".to_string(),
            ));
        }
        // As recorded, so a tool whose files no longer compile can still go.
        self.tool_record(tool_id)?;
        locked(&self.compiled).remove(&tool_id);
        self.close_and_wait(tool_id).await;
        fs::remove_dir_all(self.data_folder.network_dir(tool_id)?)?;
        self.personal_space
            .publish(PersonalOp::ToolRemoved {
                network_id: tool_id,
            })
            .await?;
        self.blobs.forget_tool(tool_id).await?;
        Ok(())
    }

    /// The bundle the tool runs as a `.tool` file: the zip of its files, to
    /// carry it elsewhere.
    pub async fn zip(&self, tool_id: NetworkId) -> Result<Vec<u8>, ToolsRuntimeError> {
        Ok(self.bundle(tool_id).await?.to_zip()?)
    }

    /// The bundle the tool runs.
    pub async fn bundle(&self, tool_id: NetworkId) -> Result<tool::ToolBundle, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        self.blobs
            .read_bundle(record.bundle_hash)
            .await?
            .ok_or(ToolsRuntimeError::NoBundle)
    }

    pub async fn installed_tools(&self) -> Vec<InstalledTool> {
        let mut installed = Vec::new();
        for record in self.tool_records() {
            installed.push(InstalledTool {
                id: record.network_id,
                manifest: self.blobs.manifest(record.bundle_hash).await,
                bundle: record.bundle_hash,
                is_identity_tool: self.identity_tool_id() == Some(record.network_id),
            });
        }
        installed
    }

    /// For each installed tool, the topics this device follows in it, read
    /// without opening any.
    pub fn followed_topics(
        &self,
    ) -> Result<HashMap<NetworkId, Vec<tool::TopicId>>, ToolsRuntimeError> {
        let mut followed = HashMap::new();
        for record in self.tool_records() {
            let dir = self.data_folder.network_dir(record.network_id)?;
            followed.insert(record.network_id, tool_node::subscribed_topics_in(&dir)?);
        }
        Ok(followed)
    }

    pub fn nodes_closed(&self) -> tokio::sync::watch::Receiver<()> {
        self.nodes_closed.subscribe()
    }

    pub async fn tool_info(&self, tool_id: NetworkId) -> Result<ToolInfo, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        let is_author = match self.get(tool_id).await {
            Ok(tool) => self.is_author(&tool)?,
            // Its files no longer make a tool: it is only there to delete.
            Err(_) => false,
        };
        Ok(ToolInfo {
            id: tool_id,
            manifest: self.blobs.manifest(record.bundle_hash).await,
            is_author,
            microphone_permission: self.microphone_permission(tool_id),
        })
    }

    pub(crate) fn tool_records(&self) -> Vec<ToolRecord> {
        self.personal_space.contents().borrow().tools.clone()
    }

    pub(crate) fn tool_record(&self, tool_id: NetworkId) -> Result<ToolRecord, ToolsRuntimeError> {
        self.find_tool_record(tool_id)
            .ok_or(ToolsRuntimeError::UnknownTool(tool_id))
    }

    fn find_tool_record(&self, tool_id: NetworkId) -> Option<ToolRecord> {
        let personal = self.personal_space.contents();
        let record = personal
            .borrow()
            .tools
            .iter()
            .find(|record| record.network_id == tool_id)
            .cloned();
        record
    }

    /// This device's key: who it is in every tool, and the author of the
    /// tools it makes.
    pub fn me(&self) -> Result<Author, ToolsRuntimeError> {
        Ok(tool_node::author(
            &self.data_folder.credentials()?.verifying_key(),
        ))
    }

    /// Whether this device made the tool, and so alone publishes its
    /// versions.
    pub fn is_author(&self, tool: &Tool) -> Result<bool, ToolsRuntimeError> {
        let me = self.me()?;
        Ok(tool.genesis().author == me)
    }

    async fn save_record(&self, record: ToolRecord) -> Result<(), ToolsRuntimeError> {
        // The record must never name a bundle the device could lose.
        self.blobs.persist().await?;
        self.personal_space
            .publish(PersonalOp::ToolInstalled(record))
            .await?;
        Ok(())
    }

    /// A blob of the tool, as it shows it: through its node, which reads
    /// private ones, and knows of no other tool's.
    pub async fn tool_blob(&self, tool_id: NetworkId, blob: &BlobHash) -> Option<ShownBlob> {
        let tool = self.get(tool_id).await.ok()?;
        let shown = self.with_node(tool, async |node| node.read_blob(blob).await);
        shown.await.ok()?.ok()?
    }

    /// The tool's icon, straight from the bundle it runs.
    pub async fn tool_icon(&self, tool_id: NetworkId) -> Option<Vec<u8>> {
        let record = self.tool_record(tool_id).ok()?;
        self.blobs.icon(record.bundle_hash).await
    }

    /// One of the files the tool's page is made of, by its path there,
    /// straight from the bundle it runs: showing a tool needs its files, not
    /// its rules compiled.
    pub async fn tool_file(&self, tool_id: NetworkId, path: &str) -> Option<Vec<u8>> {
        let record = self.tool_record(tool_id).ok()?;
        self.blobs.ui_file(record.bundle_hash, path).await
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Runs `work`, which blocks, off the async threads.
pub async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolsRuntimeError> + Send + 'static,
) -> Result<T, ToolsRuntimeError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ToolsRuntimeError::Io(io::Error::other(error)))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Device, MemRelay, record, shopping_list, told};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_installed_tools_are_listed_with_their_names_and_icons() {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let mut changes = Box::pin(marta.tools.changes());
        assert_eq!(marta.tools.installed_tools().await, Vec::new());

        let compra = marta.create(shopping_list()).await;

        let manifest = Some(Manifest {
            name: "Compra".to_string(),
            icon: "icon.svg".to_string(),
        });
        let listed = InstalledTool {
            id: compra,
            manifest: manifest.clone(),
            bundle: record(&marta, compra).bundle_hash,
            is_identity_tool: false,
        };
        assert_eq!(marta.tools.installed_tools().await, vec![listed]);
        let about = ToolInfo {
            id: compra,
            manifest,
            is_author: true,
            microphone_permission: None,
        };
        assert_eq!(marta.tools.tool_info(compra).await.unwrap(), about);
        told(
            &mut changes,
            &[
                ToolsChange::InstalledTools,
                ToolsChange::Tool { tool_id: compra },
                ToolsChange::ToolVersions { tool_id: compra },
            ],
        )
        .await;
        marta.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_a_change_did_is_what_differs_before_and_after_it() {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let compra = marta.create(shopping_list()).await;
        let mercat = marta.create(shopping_list()).await;

        let before = marta.tools.snapshot();
        let renamed = shopping_list().ui("index.html", "<h1>Compra</h1>");
        marta
            .tools
            .publish_new_version(compra, renamed.bundle())
            .await
            .unwrap();
        let changed = marta.tools.snapshot().changed_since(&before);
        for expected in [
            ToolsChange::InstalledTools,
            ToolsChange::Tool { tool_id: compra },
            ToolsChange::ToolVersions { tool_id: compra },
            ToolsChange::ToolChangeRequests { tool_id: compra },
        ] {
            assert!(
                changed.contains(&expected),
                "{expected:?} is not in {changed:?}"
            );
        }
        assert_eq!(changed.len(), 4, "{changed:?}");

        let before = marta.tools.snapshot();
        marta.tools.uninstall(mercat).await.unwrap();
        assert_eq!(
            marta.tools.snapshot().changed_since(&before),
            vec![
                ToolsChange::InstalledTools,
                ToolsChange::Tool { tool_id: mercat }
            ]
        );
        marta.close().await;
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let files = shopping_list().validate(
            "items",
            "add-item",
            "export function validate(op { return true; }",
        );
        let refused = files.bundle().compile();
        assert!(
            matches!(&refused, Err(ToolError(problems))
                if problems[0].file == "rules/topics/items/ops/add-item/validate.js"),
            "{refused:?}"
        );
    }
}
