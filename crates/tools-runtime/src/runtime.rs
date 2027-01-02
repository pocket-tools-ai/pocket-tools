mod authors;
mod bridged_calls;
mod broken_tools;
mod change_requests;
mod changes;
mod data_copy;
mod external_domains;
mod external_pages;
mod followed_queries;
mod http_requests;
mod identity;
mod invites;
mod microphone;
mod networks;
mod outside_links;
mod own_code;
mod shared_bundles;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
};

use serde::Serialize;
use tool::{
    Author, BlobHash, BundleError, Manifest, PreferredLanguages, Tool, ToolError, ToolId, ToolTexts,
};
use tool_node::{Blobs, KnownVersions, RelayUrl, Relays, ShownBlob, ToolNodeError, VersionRefusal};
use tool_relay::InviteLinks;

pub use authors::ToolAuthors;
pub use bridged_calls::{
    AllowedForNow, BridgedCallError, BridgedCallPermissions, CallTargets, ConfirmedChange,
    DecisionNeeded, PersonsDecisions, UndecidedCall,
};
pub use broken_tools::{BrokenTool, ToolToEdit};
pub use change_requests::{MyChangeRequest, RequestWording};
pub use changes::{ToolsChange, ToolsSnapshot};
pub use data_copy::{DataCopy, GroupCopy};
pub use external_domains::{
    ExternalDomainError, ExternalDomainIcon, ExternalDomainPermission, ExternalDomainToDecide,
};
pub use external_pages::{ExternalPage, ExternalPageId};
pub use http_requests::HttpResponse;
pub use identity::{AvatarChange, IdentityPermission};
pub use invites::{InviteLinksError, OpenedInvite};
pub use networks::{ToolEvent, ToolEventKind};
pub use shared_bundles::FetchSharedBundleError;
pub use versions::{CheckedTool, PublishedCheck};

use crate::{
    data_folder::DataFolder,
    personal_space::{Permission, PersonalOp, PersonalSpace, PersonalSpaceError, ToolRecord},
};
use external_pages::OpenExternalPages;
use followed_queries::FollowedQueries;
use http_requests::HttpRequestSender;
use networks::Networks;

#[derive(thiserror::Error, Debug)]
pub enum ToolsRuntimeError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(ToolId),
    #[error("tool {0} is not open")]
    NotOpen(ToolId),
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
    InviteLinks(#[from] InviteLinksError),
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

/// Every clone is the same runtime.
#[derive(Clone)]
pub struct ToolsRuntime {
    data_folder: DataFolder,
    blobs: Blobs,
    personal_space: Arc<PersonalSpace>,
    relays: Option<Relays>,
    invite_links: Option<Arc<dyn InviteLinks>>,
    iroh_relay: Option<RelayUrl>,
    networks: Arc<Networks>,
    http_request_sender: HttpRequestSender,
    preferred_languages: Arc<Mutex<PreferredLanguages>>,
    external_pages: Arc<Mutex<OpenExternalPages>>,
    tool_events: tokio::sync::mpsc::UnboundedSender<ToolEvent>,
    compiled: Arc<Mutex<HashMap<ToolId, Arc<Tool>>>>,
    /// Held during each change to a tool's files or record.
    changing: Arc<tokio::sync::Mutex<()>>,
    /// Held while what writes runs, whichever tool it is of, so that what it
    /// read is still so when it writes.
    mutating: Arc<tokio::sync::Mutex<()>>,
    followed_queries: Arc<FollowedQueries>,
    /// Also of tools whose network is closed.
    known_versions: Arc<tokio::sync::watch::Sender<HashMap<ToolId, KnownVersions>>>,
    catching_up: Arc<AtomicBool>,
    /// The topics a tool follows may have changed while its node ran.
    followed_topics_may_have_changed: Arc<tokio::sync::watch::Sender<()>>,
    following_personal_space: Arc<std::sync::OnceLock<tokio::task::JoinHandle<()>>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledTool {
    pub id: ToolId,
    /// In the language it has for the person. None when its files don't even say
    /// its name: still listed, to be deleted.
    pub manifest: Option<Manifest>,
    pub running_bundle: tool::BundleHash,
    pub is_identity_tool: bool,
    /// The person is one of its authors, and two of them published at once.
    pub has_versions_to_merge: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub id: ToolId,
    /// In the language it has for the person. None when its files don't even say
    /// its name.
    pub manifest: Option<Manifest>,
    pub running_bundle: tool::BundleHash,
    pub is_author: bool,
    /// None until the person decides.
    pub microphone_permission: Option<Permission>,
    /// None until the person decides.
    pub outside_links_permission: Option<Permission>,
    /// Those it lists in its manifest.
    pub external_domains: Vec<ExternalDomainPermission>,
}

impl ToolsRuntime {
    /// Only one runtime may have the same folder open.
    pub async fn open_in(
        data_folder: DataFolder,
        relays: Option<Relays>,
        invite_links: Option<Arc<dyn InviteLinks>>,
        iroh_relay: Option<RelayUrl>,
    ) -> Result<(Self, tokio::sync::mpsc::UnboundedReceiver<ToolEvent>), ToolsRuntimeError> {
        let personal_space = PersonalSpace::open(
            data_folder.credentials()?,
            &data_folder.personal_space_dir()?,
        )
        .await?;
        let blobs = Blobs::open(&data_folder.blob_store_dir()).await?;
        // Without a limit: nothing a tool's network says may be dropped.
        let (sending, tool_events) = tokio::sync::mpsc::unbounded_channel();
        let runtime = ToolsRuntime {
            data_folder,
            blobs,
            personal_space: Arc::new(personal_space),
            relays,
            invite_links,
            iroh_relay,
            networks: Arc::default(),
            http_request_sender: HttpRequestSender::new(),
            preferred_languages: Arc::default(),
            external_pages: Arc::default(),
            tool_events: sending,
            compiled: Arc::default(),
            changing: Arc::default(),
            mutating: Arc::default(),
            followed_queries: Arc::default(),
            known_versions: Arc::new(tokio::sync::watch::Sender::new(HashMap::new())),
            catching_up: Arc::default(),
            followed_topics_may_have_changed: Arc::new(tokio::sync::watch::Sender::new(())),
            following_personal_space: Arc::default(),
        };
        let following = runtime.follow_personal_space();
        let _ = runtime.following_personal_space.set(following);
        Ok((runtime, tool_events))
    }

    pub async fn shut_down(&self) {
        if let Some(following) = self.following_personal_space.get() {
            following.abort();
        }
        self.close_all().await;
        self.personal_space.close().await;
    }

    /// Those of the person: what tools are called and what is asked about them is
    /// said in the first that each tool has.
    pub fn preferred_languages(&self) -> PreferredLanguages {
        locked(&self.preferred_languages).clone()
    }

    pub fn set_preferred_languages(&self, languages: PreferredLanguages) {
        *locked(&self.preferred_languages) = languages;
    }

    /// Of a tool that is installed, in the language it has for the person.
    async fn manifest_for_person(&self, bundle: tool::BundleHash) -> Option<Manifest> {
        let manifest = self.blobs.manifest(bundle).await?;
        Some(manifest.in_language_for(&self.preferred_languages()))
    }

    pub async fn compiled_tool(&self, tool_id: ToolId) -> Result<Arc<Tool>, ToolsRuntimeError> {
        if let Some(tool) = locked(&self.compiled).get(&tool_id) {
            return Ok(tool.clone());
        }
        let record = self.tool_record(tool_id)?;
        let tool = self.compiled_bundle(record.bundle_hash).await?;
        // A change recorded while it compiled would be undone.
        if self.find_tool_record(tool_id).as_ref() == Some(&record) {
            locked(&self.compiled).insert(tool_id, tool.clone());
        }
        Ok(tool)
    }

    /// Leaves out those whose files no longer make a tool.
    pub async fn tools_other_than(&self, tool_id: ToolId) -> Vec<Arc<Tool>> {
        let mut other_tools = Vec::new();
        for record in self.tool_records() {
            if record.tool_id() != tool_id {
                other_tools.extend(self.compiled_tool(record.tool_id()).await.ok());
            }
        }
        other_tools
    }

    pub async fn uninstall(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        if self.identity_tool_id() == Some(tool_id) {
            return Err(ToolsRuntimeError::Refused(
                "the app needs the identity tool".to_string(),
            ));
        }
        // As recorded, so a tool whose files no longer compile can still go.
        let network_id = self.tool_record(tool_id)?.network_id;
        locked(&self.compiled).remove(&tool_id);
        self.unfollow_queries_of(tool_id);
        self.close_and_wait(tool_id).await;
        fs::remove_dir_all(self.data_folder.network_dir(network_id)?)?;
        self.personal_space
            .publish(PersonalOp::ToolRemoved { network_id })
            .await?;
        self.tell_followers_who_answers_changed();
        self.blobs.forget_network(network_id).await?;
        Ok(())
    }

    pub async fn installed_tools(&self) -> Vec<InstalledTool> {
        let mut installed = Vec::new();
        for record in self.tool_records() {
            installed.push(InstalledTool {
                id: record.tool_id(),
                manifest: self.manifest_for_person(record.bundle_hash).await,
                running_bundle: record.bundle_hash,
                is_identity_tool: self.identity_tool_id() == Some(record.tool_id()),
                has_versions_to_merge: self.has_versions_to_merge(record.tool_id()),
            });
        }
        installed
    }

    /// Opens no network. The versions topic is followed by an author, for what is asked
    /// of them, and by whoever waits for an answer.
    pub async fn followed_topics(
        &self,
    ) -> Result<HashMap<tool::NetworkId, Vec<tool::TopicId>>, ToolsRuntimeError> {
        let mut followed = HashMap::new();
        for record in self.tool_records() {
            let dir = self.data_folder.network_dir(record.network_id)?;
            let mut topics = tool_node::subscribed_topics_in(&dir)?;
            if let Ok(tool) = self.compiled_tool(record.tool_id()).await
                && (self.is_author(&tool)?
                    || tool_node::has_waiting_change_request_in(&dir, &self.me()?)?)
            {
                topics.push(tool.versions_topic_id());
            }
            followed.insert(record.network_id, topics);
        }
        Ok(followed)
    }

    pub fn followed_topics_may_have_changed(&self) -> tokio::sync::watch::Receiver<()> {
        self.followed_topics_may_have_changed.subscribe()
    }

    pub async fn tool_info(&self, tool_id: ToolId) -> Result<ToolInfo, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        let is_author = match self.tool_to_edit(tool_id).await {
            Ok(ToolToEdit { tool, .. }) => self.is_author(&tool)?,
            // Nothing can be done with it but delete it.
            Err(_) => false,
        };
        let manifest = self.manifest_for_person(record.bundle_hash).await;
        let domains = manifest
            .as_ref()
            .map(|manifest| self.external_domain_permissions(tool_id, manifest));
        Ok(ToolInfo {
            id: tool_id,
            manifest,
            running_bundle: record.bundle_hash,
            is_author,
            microphone_permission: self.microphone_permission(tool_id),
            outside_links_permission: self.outside_links_permission(tool_id),
            external_domains: domains.unwrap_or_default(),
        })
    }

    pub(crate) fn tool_records(&self) -> Vec<ToolRecord> {
        self.personal_space.contents().borrow().tools.clone()
    }

    pub(crate) fn tool_record(&self, tool_id: ToolId) -> Result<ToolRecord, ToolsRuntimeError> {
        self.find_tool_record(tool_id)
            .ok_or(ToolsRuntimeError::UnknownTool(tool_id))
    }

    fn find_tool_record(&self, tool_id: ToolId) -> Option<ToolRecord> {
        let personal = self.personal_space.contents();
        let record = personal
            .borrow()
            .tools
            .iter()
            .find(|record| record.tool_id() == tool_id)
            .cloned();
        record
    }

    /// None if this device did not clone it, or no longer has the original.
    pub fn cloned_from(&self, tool_id: ToolId) -> Option<ToolId> {
        let original = self.find_tool_record(tool_id)?.cloned_from?;
        self.find_tool_record(original)
            .map(|record| record.tool_id())
    }

    pub fn me(&self) -> Result<Author, ToolsRuntimeError> {
        Ok(tool_node::author(
            &self.data_folder.credentials()?.verifying_key(),
        ))
    }

    /// Through the tool's node, which knows of no other tool's blobs.
    pub async fn tool_blob(&self, tool_id: ToolId, blob: &BlobHash) -> Option<ShownBlob> {
        let tool = self.compiled_tool(tool_id).await.ok()?;
        let shown = self.with_node(tool, async |node| node.read_blob(blob).await);
        shown.await.ok()?.ok()?
    }

    pub async fn tool_icon(&self, tool_id: ToolId) -> Option<Vec<u8>> {
        let record = self.tool_record(tool_id).ok()?;
        self.blobs.icon(record.bundle_hash).await
    }

    /// Compiles nothing: showing a tool needs its files, not its rules.
    pub async fn tool_file(&self, tool_id: ToolId, path: &str) -> Option<Vec<u8>> {
        let record = self.tool_record(tool_id).ok()?;
        let running = record.bundle_hash;
        self.blobs.ui_file(running, path).await
    }

    /// Compiles nothing either.
    pub async fn tool_texts(
        &self,
        tool_id: ToolId,
        preferred: &PreferredLanguages,
    ) -> Option<ToolTexts> {
        let record = self.tool_record(tool_id).ok()?;
        self.blobs.texts_for(record.bundle_hash, preferred).await
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolsRuntimeError> + Send + 'static,
) -> Result<T, ToolsRuntimeError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ToolsRuntimeError::Io(io::Error::other(error)))?
}

#[cfg(test)]
mod languages_tests;

#[cfg(test)]
mod tests {

    use super::*;
    use crate::testing::{Device, MemRelay, record, shopping_list, wait_for_changes};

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
            ..Manifest::default()
        });
        let listed = InstalledTool {
            id: compra,
            manifest: manifest.clone(),
            running_bundle: record(&marta, compra).bundle_hash,
            is_identity_tool: false,
            has_versions_to_merge: false,
        };
        assert_eq!(marta.tools.installed_tools().await, vec![listed]);
        let about = ToolInfo {
            id: compra,
            manifest,
            running_bundle: record(&marta, compra).bundle_hash,
            is_author: true,
            microphone_permission: None,
            outside_links_permission: None,
            external_domains: Vec::new(),
        };
        assert_eq!(marta.tools.tool_info(compra).await.unwrap(), about);
        wait_for_changes(
            &mut changes,
            &[
                ToolsChange::InstalledTools,
                ToolsChange::Tool { tool_id: compra },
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
            ToolsChange::ToolChangeRequests { tool_id: compra },
        ] {
            assert!(
                changed.contains(&expected),
                "{expected:?} is not in {changed:?}"
            );
        }
        assert_eq!(changed.len(), 3, "{changed:?}");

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
