//! Tools as their topics see them: created, installed from a link, edited,
//! updated to the versions their owner publishes, and carried over to a new
//! network when a version changes the rules.
//!
//! Who may do what:
//! - the owner (the device whose key the tool's key starts with) publishes
//!   versions: editing the tool or accepting a change request does;
//! - anyone else who edits it sends a change request with the whole edited
//!   bundle, and keeps running the edit if it only changes the look (same
//!   rules, same network); an edit that changes the rules waits for the owner;
//! - every device follows the tool's topic and moves to each new version on
//!   its own, checking it first: its bundle must be the one named, its rules
//!   the ones named, and when the rules changed, the migration must give,
//!   on this device, exactly what the owner published.

use std::{fs, sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use tool::{Op, Tool, ToolBundle, TopicRef, migration_checksum};
use tool_node::{MigrationCheck, SnapshotRead, SnapshotTopic, ToolStore};
use tool_registry::{Description, Migration, ToolKey, ToolState, Version};

use super::{Tools, ToolsError, locked, off_the_runtime, write};
use crate::{app_node::ToolRecord, links::MAX_ZIP_BYTES};

/// How long a link may take to bring the tool's topic.
const LINK_TIMEOUT: Duration = Duration::from_secs(30);
/// How long checking a migration may wait for the older network to arrive.
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(60);
/// What a fetched zip may unpack to, so a stranger's version can't fill the
/// device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
/// Next to a network's databases: this device's own operations a migration
/// left behind, or a clone's original's operations, which the tool may carry
/// over through `carriedOver`.
pub(super) const CARRIED_OVER_FILE: &str = "carried-over.json";

/// An operation the tool may carry over into its own network: its own that
/// a migration left behind, or the original's data in a clone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CarriedOverOp {
    pub topic: TopicRef,
    pub op: Op,
}

/// A tool from a link, checked, waiting for the person to agree to install
/// it.
pub struct PendingInstall {
    pub tool: Tool,
    pub key: Option<ToolKey>,
    pub version: Option<String>,
    pub description: Option<Description>,
    verified: Option<Verified>,
}

impl PendingInstall {
    /// A tool from a file, which installing makes a new tool of this device's.
    pub fn from_file(tool: Tool) -> Self {
        PendingInstall {
            tool,
            key: None,
            version: None,
            description: None,
            verified: None,
        }
    }
}

/// What a migration checked on this device gives the new network.
struct Verified {
    check: MigrationCheck,
    left_behind: Vec<CarriedOverOp>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EditOutcome {
    /// The owner's edit is the tool's newest version.
    Published { version: String },
    /// Sent to the owner; `applied` when this device runs it meanwhile, which
    /// it does when only the look changed.
    Requested {
        change_request: String,
        applied: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    UpToDate,
    Updated(String),
    /// Will be tried again when something new arrives or the tool closes.
    Later(String),
    Untrusted(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub owner: bool,
    pub open_change_requests: usize,
    pub untrusted: bool,
    pub local_edit: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestView {
    pub hash: String,
    pub author: String,
    pub summary: String,
    pub timestamp: u64,
    /// Whether accepting it changes the rules, and so moves the data.
    pub changes_rules: bool,
    /// Built on an older version than the newest: accepting it replaces
    /// whatever changed since.
    pub outdated: bool,
}

impl Tools {
    /// Starts following every installed tool's topic, and gives a topic to
    /// tools recorded before they had one.
    pub async fn start(&self) {
        if let Some(mut checks) = locked(&self.pending_update_checks).take() {
            let tools = self.clone();
            tokio::spawn(async move {
                while let Some(tool_id) = checks.recv().await {
                    match tools.check_for_update(&tool_id).await {
                        Ok(UpdateOutcome::Later(reason)) => {
                            log::info!("{tool_id} will update later: {reason}");
                        }
                        Ok(_) => {}
                        Err(error) => log::error!("Could not update {tool_id}: {error}"),
                    }
                }
            });
        }
        for record in self.recorded() {
            if record.tool_key.is_none()
                && let Err(error) = self.adopt(&record).await
            {
                log::error!("Could not give {} a topic: {error}", record.tool_id);
                continue;
            }
            self.follow_versions(&record.tool_id);
        }
    }

    /// A tool recorded before tools had topics becomes this device's: it
    /// moves to the network of its key, empty.
    async fn adopt(&self, record: &ToolRecord) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        let key = self.registry.new_key();
        let tool = self.get(&record.tool_id).await?;
        let tool = Arc::new((*tool).clone().for_tool_key(&key.to_string()));
        let version = self.publish_first_version(&key, &tool, None).await?;
        locked(&self.compiled).insert(record.tool_id.clone(), tool.clone());
        self.save_record(ToolRecord {
            network_id: tool.network_id().to_hex().to_string(),
            tool_key: Some(key.to_string()),
            version: Some(version),
            ..record.clone()
        })
        .await
    }

    /// Gets the tool a link names: its topic, its newest version and that
    /// version's zip, all checked. Gives the id of the tool if it is
    /// installed already.
    pub async fn check_link(
        &self,
        key: &ToolKey,
    ) -> Result<Result<PendingInstall, String>, ToolsError> {
        if let Some(installed) = self
            .recorded()
            .into_iter()
            .find(|record| record.tool_key.as_deref() == Some(key.to_string().as_str()))
        {
            return Ok(Err(installed.tool_id));
        }
        let started = tokio::time::Instant::now();
        let mut state = self.registry.wait_for_version(key, LINK_TIMEOUT).await?;
        // Newer versions may still be arriving, and only the newest one's zip
        // needs to be in the mailbox: fetch again from what arrived meanwhile.
        let (version, tool) = loop {
            let version = state.latest_version().expect("waited for one").clone();
            match self.fetch_version(key, &version).await {
                Ok(tool) => break (version, tool),
                Err(ToolsError::Sharing(error)) if started.elapsed() < LINK_TIMEOUT => {
                    log::info!("Fetching {key} again: {error}");
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    state = self.registry.state(key).await?;
                }
                Err(error) => return Err(error),
            }
        };
        let verified = match &version.migration {
            Some(_) => Some(self.verify_migration(&state, &version, &tool, true).await?),
            None => None,
        };
        Ok(Ok(PendingInstall {
            tool: (*tool).clone(),
            key: Some(key.clone()),
            version: Some(version.hash),
            description: state.description,
            verified,
        }))
    }

    /// Installs a checked tool; gives its id. One from a file becomes a new
    /// tool owned by this device, with a topic of its own.
    pub async fn install(&self, pending: PendingInstall) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let from_link = pending.key.is_some();
        let (key, version, tool) = match pending.key {
            Some(key) => {
                let tool = Arc::new(pending.tool.for_tool_key(&key.to_string()));
                (
                    key,
                    pending.version.expect("a link's tool has a version"),
                    tool,
                )
            }
            None => {
                let key = self.registry.new_key();
                let tool = Arc::new(pending.tool.for_tool_key(&key.to_string()));
                let version = self.publish_first_version(&key, &tool, None).await?;
                (key, version, tool)
            }
        };
        let network_id = tool.network_id().to_hex().to_string();
        if let Some(verified) = pending.verified {
            self.prepare_network(&network_id, &verified)?;
        }
        let zip = tool.bundle().to_zip()?;
        let bundle_hash = self.blobs.put(&zip).await?;
        let tool_id = write(&self.files, &tool)?;
        locked(&self.compiled).insert(tool_id.clone(), tool.clone());
        self.save_record(ToolRecord {
            tool_id: tool_id.clone(),
            bundle_hash,
            network_id,
            tool_key: Some(key.to_string()),
            version: Some(version),
            local_edit: false,
            untrusted_version: None,
            // Installed from a link, it is shared already.
            shared: from_link,
        })
        .await?;
        self.follow_versions(&tool_id);
        Ok(tool_id)
    }

    /// Describes a new tool of this device's and publishes `tool` as its
    /// first version; gives the version's hash.
    pub(super) async fn publish_first_version(
        &self,
        key: &ToolKey,
        tool: &Tool,
        description: Option<Description>,
    ) -> Result<String, ToolsError> {
        let description = description.unwrap_or_else(|| Description {
            name: tool.manifest.name.chars().take(80).collect(),
            ..Default::default()
        });
        self.registry.describe(key, &description).await?;
        // Nobody else has the tool yet: its zip goes to the mailbox once it is
        // shared.
        let bundle = self.upload(tool, false).await?;
        Ok(self
            .registry
            .publish_version(
                key,
                &Version {
                    hash: String::new(),
                    bundle,
                    rules: tool.rules_id().to_hex().to_string(),
                    accepts: None,
                    migration: None,
                },
            )
            .await?)
    }

    /// Keeps the tool's zip on this device and, `to_mailbox`, hands it to the
    /// mailbox, so others can fetch it while this device is away; gives its
    /// hash.
    pub(crate) async fn upload(&self, tool: &Tool, to_mailbox: bool) -> Result<String, ToolsError> {
        let zip = tool.bundle().to_zip()?;
        if zip.len() as u64 > MAX_ZIP_BYTES {
            return Err(ToolsError::Refused(format!(
                "the tool is larger than {MAX_ZIP_BYTES} bytes"
            )));
        }
        let hash = self.blobs.put(&zip).await?;
        if to_mailbox && self.mailbox_url.is_some() {
            self.sharing.share(zip).await?;
        }
        Ok(hash)
    }

    /// The link that installs the tool; hands its zip to the mailbox again,
    /// so the link works for longer.
    pub async fn share_link(&self, tool_id: &str) -> Result<String, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let key = self.key_of(&record)?;
        let state = self.registry.state(&key).await?;
        if let Some(version) = state.latest_version()
            && let Some(zip) = self.blobs.read(&version.bundle).await
            && self.mailbox_url.is_some()
        {
            self.sharing.share(zip).await?;
        }
        if !record.shared {
            let _changing = self.changing.lock().await;
            if let Some(record) = self.record(tool_id) {
                self.save_record(ToolRecord {
                    shared: true,
                    ..record
                })
                .await?;
            }
        }
        Ok(crate::links::share_link(&key))
    }

    /// The zip of a version, fetched and checked: it must be the zip the
    /// version names, make a tool, and have the rules the version names.
    async fn fetch_version(
        &self,
        key: &ToolKey,
        version: &Version,
    ) -> Result<Arc<Tool>, ToolsError> {
        let tool = self.fetch_bundle(key, &version.bundle).await?;
        if tool.rules_id().to_hex().as_str() != version.rules {
            return Err(ToolsError::Untrusted(
                "its rules are not the ones it names".to_string(),
            ));
        }
        Ok(tool)
    }

    async fn fetch_bundle(&self, key: &ToolKey, bundle: &str) -> Result<Arc<Tool>, ToolsError> {
        let zip = self.sharing.fetch(bundle).await?;
        // Whoever the zip came from, it must be the one named.
        if blake3::hash(&zip).to_hex().as_str() != bundle {
            // The mailbox's fault, not the owner's: try again later.
            return Err(ToolsError::NotYet(
                "the zip that arrived is not the one named".to_string(),
            ));
        }
        let key = key.to_string();
        let tool =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?))
                .await?;
        Ok(Arc::new(tool.for_tool_key(&key)))
    }

    /// Edits the tool with `bundle`, as its owner or as a suggestion to the
    /// owner; `summary` says what changed, for the owner to read.
    pub async fn edit(
        &self,
        tool_id: &str,
        bundle: ToolBundle,
        summary: &str,
    ) -> Result<EditOutcome, ToolsError> {
        let edited = off_the_runtime(move || Ok(bundle.compile()?)).await?;
        let _changing = self.changing.lock().await;
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let key = self.key_of(&record)?;
        let edited = Arc::new(edited.for_tool_key(&key.to_string()));
        if key.owner() == self.registry.author() {
            let version = self.publish_version(&record, &key, edited, None).await?;
            return Ok(EditOutcome::Published { version });
        }
        let current = self.get(tool_id).await?;
        let based_on = record
            .version
            .clone()
            .ok_or_else(|| ToolsError::Refused("this tool has no version yet".to_string()))?;
        // The owner fetches it from the mailbox.
        let bundle_hash = self.upload(&edited, true).await?;
        let change_request = self
            .registry
            .request_change(
                &key,
                &bundle_hash,
                edited.rules_id().to_hex().as_str(),
                &based_on,
                summary,
            )
            .await?;
        // Only the look changed: same rules, same network, same data.
        let applied = edited.rules_id() == current.rules_id();
        if applied {
            self.close(tool_id).await;
            self.replace_files(tool_id, edited)?;
            self.save_record(ToolRecord {
                bundle_hash,
                local_edit: true,
                ..record
            })
            .await?;
        }
        Ok(EditOutcome::Requested {
            change_request,
            applied,
        })
    }

    /// What people suggested that no version took in yet; only the owner
    /// sees them.
    pub async fn change_requests(
        &self,
        tool_id: &str,
    ) -> Result<Vec<ChangeRequestView>, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let key = self.key_of(&record)?;
        if key.owner() != self.registry.author() {
            return Ok(Vec::new());
        }
        let current = self.get(tool_id).await?;
        let state = self.registry.state(&key).await?;
        let latest = state.latest_version().map(|version| version.hash.clone());
        Ok(state
            .open_change_requests()
            .into_iter()
            .map(|request| ChangeRequestView {
                hash: request.hash.clone(),
                author: request.author.clone(),
                summary: request.summary.clone(),
                timestamp: request.timestamp,
                changes_rules: request.rules != current.rules_id().to_hex().as_str(),
                outdated: latest.as_deref() != Some(request.based_on.as_str()),
            })
            .collect())
    }

    /// Takes someone's suggested change as the tool's newest version.
    pub async fn accept(&self, tool_id: &str, request_hash: &str) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let key = self.key_of(&record)?;
        if key.owner() != self.registry.author() {
            return Err(ToolsError::Refused(
                "only the tool's owner can accept changes".to_string(),
            ));
        }
        let state = self.registry.state(&key).await?;
        let request = state
            .open_change_requests()
            .into_iter()
            .find(|request| request.hash == request_hash)
            .cloned()
            .ok_or_else(|| {
                ToolsError::Refused("there is no such open change request".to_string())
            })?;
        let suggested = self.fetch_bundle(&key, &request.bundle).await?;
        if suggested.rules_id().to_hex().as_str() != request.rules {
            return Err(ToolsError::Untrusted(
                "the change's rules are not the ones it names".to_string(),
            ));
        }
        self.publish_version(&record, &key, suggested, Some(request.hash))
            .await
    }

    /// Publishes `tool` as the owner's newest version and moves to it. When
    /// the rules change, the data is carried over to the new network first.
    async fn publish_version(
        &self,
        record: &ToolRecord,
        key: &ToolKey,
        tool: Arc<Tool>,
        accepts: Option<String>,
    ) -> Result<String, ToolsError> {
        let current = self.get(&record.tool_id).await?;
        let rules = tool.rules_id().to_hex().to_string();
        self.close(&record.tool_id).await;
        let migration = if tool.rules_id() == current.rules_id() {
            None
        } else {
            let state = self.registry.state(key).await?;
            let rules = tool.rules_id().to_hex().to_string();
            if state.versions.iter().any(|earlier| earlier.rules == rules) {
                return Err(ToolsError::Refused(
                    "an earlier version had these rules, and its data is still there: clone the tool instead".to_string(),
                ));
            }
            Some(self.migrate(record, &current, &tool).await?)
        };
        let bundle = self.upload(&tool, record.shared).await?;
        let version = self
            .registry
            .publish_version(
                key,
                &Version {
                    hash: String::new(),
                    bundle: bundle.clone(),
                    rules,
                    accepts,
                    migration,
                },
            )
            .await?;
        self.replace_files(&record.tool_id, tool.clone())?;
        self.save_record(ToolRecord {
            bundle_hash: bundle,
            network_id: tool.network_id().to_hex().to_string(),
            version: Some(version.clone()),
            local_edit: false,
            untrusted_version: None,
            ..record.clone()
        })
        .await?;
        Ok(version)
    }

    /// As the owner: carries every public topic of the current network over
    /// to `tool`'s, through its `migrate.js`, and gives what the version says
    /// about it. Tried in full before anything is published.
    async fn migrate(
        &self,
        record: &ToolRecord,
        current: &Arc<Tool>,
        tool: &Arc<Tool>,
    ) -> Result<Migration, ToolsError> {
        let holder = format!("migration:{}", record.tool_id);
        let old = self.open_as(&holder, current.clone()).await?;
        let store = old.store().clone();
        let read = off_the_runtime(move || {
            let snapshot = store.snapshot()?;
            match store.snapshot_ops(&snapshot)? {
                SnapshotRead::Ops(inputs) => Ok((snapshot, inputs)),
                // Only an operation built on another topic could do this,
                // which the processors refuse.
                SnapshotRead::Missing(missing) => Err(ToolsError::Refused(format!(
                    "this device's data reaches operations it doesn't have: {missing:?}"
                ))),
            }
        })
        .await;
        self.close(&holder).await;
        let (snapshot, inputs) = read?;
        let owner = self.registry.author();
        let new_tool = tool.clone();
        let (migrated, check) = off_the_runtime(move || {
            let migrated = match new_tool.migrate {
                Some(_) => new_tool
                    .migrate_ops(&inputs)
                    .map_err(|error| ToolsError::Refused(error.to_string()))?,
                None => Vec::new(),
            };
            let check = ToolStore::try_migration(new_tool, &owner, &migrated)
                .map_err(|error| ToolsError::Refused(error.to_string()))?;
            Ok((migrated, check))
        })
        .await?;
        let network_id = tool.network_id().to_hex().to_string();
        self.prepare_network(
            &network_id,
            &Verified {
                check,
                left_behind: Vec::new(),
            },
        )?;
        let new = self.open_as(&holder, tool.clone()).await?;
        let published = async {
            for op in &migrated {
                new.publish_migrated(op).await?;
            }
            Ok::<_, ToolsError>(())
        }
        .await;
        self.close(&holder).await;
        published?;
        Ok(Migration {
            from_rules: current.rules_id().to_hex().to_string(),
            from_bundle: record.bundle_hash.clone(),
            snapshot,
            checksum: migration_checksum(&migrated),
        })
    }

    /// Writes what a checked migration gives the new network before it first
    /// opens: what it accepts as carried over, and what this device's own
    /// operations it left behind.
    fn prepare_network(&self, network_id: &str, verified: &Verified) -> Result<(), ToolsError> {
        let dir = self.files.network_dir(network_id)?;
        // A network the tool comes back to keeps accepting what an earlier
        // migration carried into it, for peers who sync it only now.
        let mut check = verified.check.clone();
        if let Some(earlier) = MigrationCheck::load(&dir)?
            && earlier.owner == check.owner
        {
            let mut expected = earlier.expected;
            expected.extend(check.expected.into_iter());
            expected.sort_by(|a, b| {
                (&a.topic, &a.op_type, &a.payload, &a.origin.hash).cmp(&(
                    &b.topic,
                    &b.op_type,
                    &b.payload,
                    &b.origin.hash,
                ))
            });
            expected.dedup();
            check.expected = expected;
        }
        check.save(&dir)?;
        if !verified.left_behind.is_empty() {
            add_carried_over(&dir, &verified.left_behind)?;
        }
        Ok(())
    }

    /// Checks, on this device, the migration `version` says it made: runs it
    /// over the older network as it was at the snapshot, and compares. `tool`
    /// is the version's own, fetched and checked.
    ///
    /// Every operation the owner signed in the older network must be in the
    /// snapshot: they can't leave out their own, or anything those built on.
    /// What anyone else wrote after the snapshot, or the owner never saw, is
    /// left behind; this device's own is offered to the new version.
    async fn verify_migration(
        &self,
        state: &ToolState,
        version: &Version,
        tool: &Arc<Tool>,
        installing: bool,
    ) -> Result<Verified, ToolsError> {
        let migration = version
            .migration
            .as_ref()
            .expect("only versions with a migration are verified");
        if migration.from_rules == version.rules {
            return Err(ToolsError::Untrusted(
                "it migrates to the same rules".to_string(),
            ));
        }
        if used_before(state, version) {
            return Err(ToolsError::Untrusted(
                "it migrates into rules an earlier version had, whose network has data".to_string(),
            ));
        }
        let previous = state.migrated_from(version).ok_or_else(|| {
            ToolsError::Untrusted("it migrates from a version that was never published".to_string())
        })?;
        let old_tool = self.fetch_version(&state.key, previous).await?;
        let old_network = old_tool.network_id().to_hex().to_string();
        // The older network accepts what was carried over into it only once
        // that migration was checked too.
        if previous.migration.is_some()
            && MigrationCheck::load(&self.files.network_dir(&old_network)?)?.is_none()
        {
            let earlier =
                Box::pin(self.verify_migration(state, previous, &old_tool, installing)).await?;
            self.prepare_network(
                &old_network,
                &Verified {
                    check: earlier.check,
                    left_behind: Vec::new(),
                },
            )?;
        }
        let holder = format!("verifying:{}:{}", state.key, version.hash);
        let old = self.open_as(&holder, old_tool.clone()).await?;
        let read = self.read_snapshot(&old, &migration.snapshot).await;
        let outside = read.as_ref().ok().map(|_| {
            (
                old.store()
                    .outside_snapshot(&migration.snapshot, state.key.owner()),
                old.store()
                    .outside_snapshot(&migration.snapshot, &self.registry.author()),
            )
        });
        self.close(&holder).await;
        let inputs = read?;
        let (owners, mine) = outside.expect("read when the snapshot was");
        if !owners?.is_empty() {
            return Err(ToolsError::Untrusted(
                "the owner left some of their own operations out of the migration".to_string(),
            ));
        }
        let new_tool = tool.clone();
        let migrated = off_the_runtime(move || match new_tool.migrate {
            Some(_) => new_tool
                .migrate_ops(&inputs)
                .map_err(|error| ToolsError::Untrusted(error.to_string())),
            None => Ok(Vec::new()),
        })
        .await?;
        if migration_checksum(&migrated) != migration.checksum {
            return Err(ToolsError::Untrusted(
                "its migration does not make what it says".to_string(),
            ));
        }
        let check = MigrationCheck::new(state.key.owner(), tool, &migrated)
            .map_err(|error| ToolsError::Untrusted(error.to_string()))?;
        // Someone installing has no operations of their own to leave behind.
        let left_behind = if installing {
            Vec::new()
        } else {
            mine?
                .into_iter()
                .map(|(topic, op)| CarriedOverOp { topic, op })
                .collect()
        };
        Ok(Verified { check, left_behind })
    }

    /// The operations the snapshot reaches, once they have all arrived.
    async fn read_snapshot(
        &self,
        node: &tool_node::ToolNode,
        snapshot: &[SnapshotTopic],
    ) -> Result<Vec<tool::MigrationInput>, ToolsError> {
        tool_node::check_snapshot_size(snapshot)
            .map_err(|error| ToolsError::Untrusted(error.to_string()))?;
        for entry in snapshot {
            node.topic(&entry.topic.topic_type, &entry.topic.key)
                .await
                .map_err(|error| ToolsError::Untrusted(error.to_string()))?;
        }
        let read = tokio::time::timeout(SNAPSHOT_TIMEOUT, async {
            loop {
                match node.store().snapshot_ops(snapshot)? {
                    SnapshotRead::Ops(inputs) => return Ok::<_, ToolsError>(inputs),
                    SnapshotRead::Missing(_) => {
                        tokio::time::sleep(Duration::from_millis(200)).await
                    }
                }
            }
        })
        .await;
        match read {
            Ok(read) => read,
            Err(_) => Err(ToolsError::NotYet(
                "the older version's data has not all arrived".to_string(),
            )),
        }
    }
}

/// Adds to what the network's tool may carry over, each operation once.
pub(super) fn add_carried_over(
    dir: &std::path::Path,
    adding: &[CarriedOverOp],
) -> Result<(), ToolsError> {
    let path = dir.join(CARRIED_OVER_FILE);
    let mut carried: Vec<CarriedOverOp> = match fs::read(&path) {
        Ok(json) => serde_json::from_slice(&json)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    for op in adding {
        if !carried.iter().any(|known| known.op.hash == op.op.hash) {
            carried.push(op.clone());
        }
    }
    let partial = path.with_extension("partial");
    fs::write(&partial, serde_json::to_vec(&carried)?)?;
    fs::rename(partial, path)?;
    Ok(())
}

/// Whether an earlier version had the same rules as `version`: its network,
/// the same one, already holds that version's data.
fn used_before(state: &ToolState, version: &Version) -> bool {
    state
        .versions
        .iter()
        .take_while(|earlier| earlier.hash != version.hash)
        .any(|earlier| earlier.rules == version.rules)
}

impl Tools {
    /// Moves the tool to its owner's newest version, if this device is not on
    /// it: a new look straight away, new rules once their migration checks
    /// out. Waits while the tool is open.
    pub async fn check_for_update(&self, tool_id: &str) -> Result<UpdateOutcome, ToolsError> {
        let _changing = self.changing.lock().await;
        let Some(record) = self.record(tool_id) else {
            return Ok(UpdateOutcome::UpToDate);
        };
        let key = self.key_of(&record)?;
        // The owner is where versions come from.
        if key.owner() == self.registry.author() {
            return Ok(UpdateOutcome::UpToDate);
        }
        let state = self.registry.state(&key).await?;
        let Some(latest) = state.latest_version().cloned() else {
            return Ok(UpdateOutcome::UpToDate);
        };
        let already = record.version.as_deref() == Some(latest.hash.as_str())
            || record.untrusted_version.as_deref() == Some(latest.hash.as_str());
        if already {
            return Ok(UpdateOutcome::UpToDate);
        }
        if self.is_open(tool_id).await {
            return Ok(UpdateOutcome::Later("the tool is open".to_string()));
        }
        match self.update_to(&record, &key, &state, &latest).await {
            Ok(()) => Ok(UpdateOutcome::Updated(latest.hash)),
            Err(ToolsError::NotYet(reason)) => Ok(UpdateOutcome::Later(reason)),
            Err(ToolsError::Untrusted(reason)) => {
                log::warn!(
                    "Version {} of {tool_id} can't be trusted: {reason}",
                    latest.hash
                );
                self.save_record(ToolRecord {
                    untrusted_version: Some(latest.hash.clone()),
                    ..record
                })
                .await?;
                Ok(UpdateOutcome::Untrusted(reason))
            }
            // Fetching may fail for now: the next arrival tries again.
            Err(error) => Ok(UpdateOutcome::Later(error.to_string())),
        }
    }

    async fn update_to(
        &self,
        record: &ToolRecord,
        key: &ToolKey,
        state: &ToolState,
        latest: &Version,
    ) -> Result<(), ToolsError> {
        let tool = self.fetch_version(key, latest).await?;
        let current = self.get(&record.tool_id).await?;
        // A migration into the rules this device is on would pour data into
        // a network that has some: checked, and refused, like any other.
        if tool.rules_id() != current.rules_id() || latest.migration.is_some() {
            if latest.migration.is_none() {
                return Err(ToolsError::Untrusted(
                    "it changes the rules without carrying the data over".to_string(),
                ));
            }
            let verified = self.verify_migration(state, latest, &tool, false).await?;
            self.prepare_network(tool.network_id().to_hex().as_str(), &verified)?;
        }
        let previous_bundle = record.bundle_hash.clone();
        let bundle_hash = self.blobs.put(&tool.bundle().to_zip()?).await?;
        self.replace_files(&record.tool_id, tool.clone())?;
        self.save_record(ToolRecord {
            bundle_hash: bundle_hash.clone(),
            network_id: tool.network_id().to_hex().to_string(),
            version: Some(latest.hash.clone()),
            local_edit: false,
            untrusted_version: None,
            ..record.clone()
        })
        .await?;
        if previous_bundle != bundle_hash
            && !self
                .recorded()
                .iter()
                .any(|other| other.bundle_hash == previous_bundle)
        {
            self.blobs.forget(&previous_bundle).await?;
        }
        Ok(())
    }

    /// Asks for the tool to be checked for a newer version, after whatever
    /// is being checked now.
    pub(super) fn request_update_check(&self, tool_id: &str) {
        let _ = self.update_checks.send(tool_id.to_string());
    }

    /// Follows the tool's topic, moving to each new version as it arrives.
    pub(super) fn follow_versions(&self, tool_id: &str) {
        let Some(key) = self
            .record(tool_id)
            .and_then(|record| record.tool_key)
            .and_then(|key| key.parse::<ToolKey>().ok())
        else {
            return;
        };
        let registry = self.registry.clone();
        let checks = self.update_checks.clone();
        let id = tool_id.to_string();
        let watcher = tokio::spawn(async move {
            use futures::StreamExt;
            let Ok(states) = registry.watch(&key).await else {
                return;
            };
            let mut states = std::pin::pin!(states);
            while states.next().await.is_some() {
                if checks.send(id.clone()).is_err() {
                    return;
                }
            }
        });
        if let Some(previous) = locked(&self.watchers).insert(tool_id.to_string(), watcher) {
            previous.abort();
        }
    }

    pub async fn status(&self, tool_id: &str) -> Result<ToolStatus, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let owner = match self.key_of(&record) {
            Ok(key) => key.owner() == self.registry.author(),
            Err(_) => false,
        };
        let open_change_requests = if owner {
            self.change_requests(tool_id).await?.len()
        } else {
            0
        };
        Ok(ToolStatus {
            owner,
            open_change_requests,
            untrusted: record.untrusted_version.is_some(),
            local_edit: record.local_edit,
        })
    }

    /// What the tool may carry over into its network: this device's own
    /// operations a migration left behind, or a clone's original's data.
    pub async fn carried_over(&self, tool_id: &str) -> Result<Vec<CarriedOverOp>, ToolsError> {
        let tool = self.get(tool_id).await?;
        let dir = self
            .files
            .network_dir(tool.network_id().to_hex().as_str())?;
        match fs::read(dir.join(CARRIED_OVER_FILE)) {
            Ok(json) => Ok(serde_json::from_slice(&json)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error.into()),
        }
    }
}
