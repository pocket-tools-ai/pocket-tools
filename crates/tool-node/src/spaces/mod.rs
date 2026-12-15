//! The tool's own private topics: the ones its rules mark private, which
//! only their members read and write.

mod open_space;

pub(crate) use open_space::{OpenSpace, OpenSpaces};

use std::{ops::Deref, str::FromStr, sync::Arc};

use p2panda::{
    spaces::{AccessLevel, ActorId, Space, SpaceSubscription},
    streams::StreamEvent,
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use tokio::{
    sync::{MappedMutexGuard, Mutex, MutexGuard, broadcast, watch},
    task::AbortHandle,
};
use tokio_stream::StreamExt;
use tool::{
    BlobHash,
    api::{Member, not_stored_for_private_topic},
};

use crate::{
    Blobs, Envelope, StoreError, ToolNodeError, ToolStore, Topic, TopicId,
    envelope::{draft, publish_error, take_in},
    ephemeral::Ephemeral,
    open_topic::Payload,
    peers::Peers,
    relay::NodeRelay,
    topics::TopicLogs,
};

pub(crate) fn space_error(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Space(error.to_string())
}

/// A private topic as this device is subscribed to it: p2panda's space once this
/// device is in it, and who else is.
pub(crate) struct PrivateSpace<M: Payload> {
    pub topic: TopicId,
    pub joined: Mutex<Option<Space<M>>>,
    pub members: watch::Sender<Vec<Member>>,
    /// The node's: told this topic each time its members change.
    members_changed: broadcast::Sender<TopicId>,
}

impl<M: Payload> PrivateSpace<M> {
    pub fn new(topic: TopicId, members_changed: broadcast::Sender<TopicId>) -> Self {
        PrivateSpace {
            topic,
            joined: Mutex::default(),
            members: watch::Sender::default(),
            members_changed,
        }
    }

    /// p2panda's space, once this device is in it.
    pub async fn joined(&self) -> Result<MappedMutexGuard<'_, Space<M>>, ToolNodeError> {
        MutexGuard::try_map(self.joined.lock().await, Option::as_mut)
            .map_err(|_| space_error("this device is not in that topic yet"))
    }

    pub fn show_members(&self, members: impl IntoIterator<Item = (ActorId, AccessLevel)>) {
        let mut members: Vec<Member> = members
            .into_iter()
            .map(|(member, access)| Member {
                member: member.to_hex(),
                access: access_name(access).to_string(),
            })
            .collect();
        members.sort_by(|a, b| a.member.cmp(&b.member));
        let changed = self.members.send_if_modified(|shown| {
            let changed = *shown != members;
            *shown = members;
            changed
        });
        if changed {
            // Nobody may be listening.
            let _ = self.members_changed.send(self.topic);
        }
    }

    pub async fn refresh_members(&self) {
        let joined = self.joined.lock().await;
        if let Some(space) = joined.as_ref()
            && let Ok(members) = space.members().await
        {
            self.show_members(members);
        }
    }
}

fn access_name(access: AccessLevel) -> &'static str {
    match access {
        AccessLevel::Pull => "pull",
        AccessLevel::Read => "read",
        AccessLevel::Write => "write",
        AccessLevel::Manage => "manage",
    }
}

pub(crate) fn access_level(name: &str) -> Option<AccessLevel> {
    match name {
        "read" => Some(AccessLevel::Read),
        "write" => Some(AccessLevel::Write),
        "manage" => Some(AccessLevel::Manage),
        _ => None,
    }
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn from_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}

/// The tool's own private topics that this device syncs, with what it has
/// of them.
pub(crate) struct ToolSpaces {
    /// Shared with the node's blobs, which encrypts to a space what is
    /// stored for it, and reads it.
    pub(crate) open_spaces: Arc<OpenSpaces<Envelope>>,
    pub(crate) p2panda: Arc<p2panda::Node>,
    /// p2panda's own store of the tool's logs, as signed.
    pub(crate) logs: SqliteStore,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) relay: NodeRelay,
    pub(crate) peers: Option<Arc<Peers>>,
    pub(crate) ephemeral: Ephemeral,
    pub(crate) me: String,
    pub(crate) members_changed: broadcast::Sender<TopicId>,
}

impl ToolSpaces {
    /// Starts a private topic of this type, with this device as its first
    /// member, able to add others. p2panda gives it its ref.
    pub(crate) async fn create(
        self: &Arc<Self>,
        topic_type: &str,
    ) -> Result<SpaceTopic, ToolNodeError> {
        if !self.store.operations.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()).into());
        }
        let (mut open, operations, ephemeral_messages) = OpenSpace::create(
            &self.p2panda,
            self.logs.clone(),
            self.members_changed.clone(),
        )
        .await?;
        let topic = self.store.operations.space(topic_type, open.space.topic)?;
        self.attach_what_arrives(&mut open, &topic, operations, ephemeral_messages);
        let open = self
            .open_spaces
            .get_or_open(topic.id, async { Ok(open) })
            .await?;
        self.relay.nudge();
        Ok(self.handle(open))
    }

    /// Starts syncing a private topic someone shared, unless it is open
    /// already: pending until someone in it adds this device.
    pub(crate) async fn wait_to_join(
        self: &Arc<Self>,
        topic: &Topic,
    ) -> Result<SpaceTopic, ToolNodeError> {
        let opening = async {
            let (mut open, operations, ephemeral_messages) = OpenSpace::wait_to_join(
                &self.p2panda,
                topic.id,
                self.logs.clone(),
                self.members_changed.clone(),
            )
            .await?;
            self.attach_what_arrives(&mut open, topic, operations, ephemeral_messages);
            self.relay.nudge();
            Ok(open)
        };
        let open = self.open_spaces.get_or_open(topic.id, opening).await?;
        Ok(self.handle(open))
    }

    pub(crate) async fn get(self: &Arc<Self>, topic_id: &TopicId) -> Option<SpaceTopic> {
        let open = self.open_spaces.get(topic_id).await?;
        Some(self.handle(open))
    }

    fn handle(self: &Arc<Self>, open: Arc<OpenSpace<Envelope>>) -> SpaceTopic {
        SpaceTopic {
            spaces: self.clone(),
            logs: TopicLogs {
                id: open.space.topic,
                operations: self.store.operations.clone(),
            },
            open,
        }
    }

    fn attach_what_arrives(
        &self,
        open: &mut OpenSpace<Envelope>,
        topic: &Topic,
        operations: SpaceSubscription<Envelope>,
        ephemeral_messages: crate::open_topic::EphemeralSubscription,
    ) {
        let space = open.space.clone();
        open.attach(self.receive(space.clone(), operations));
        open.attach(
            self.ephemeral
                .listen(topic.clone(), Some(space), ephemeral_messages),
        );
    }

    /// Takes in every operation p2panda delivers for the private topic,
    /// then tells p2panda it has been dealt with, so it is not replayed at
    /// the next start; and shows who is in it as that changes. Until the
    /// task it gives is aborted.
    fn receive(
        &self,
        space: Arc<PrivateSpace<Envelope>>,
        mut events: SpaceSubscription<Envelope>,
    ) -> AbortHandle {
        let (store, peers) = (self.store.clone(), self.peers.clone());
        let receiving = tokio::spawn(async move {
            while let Some(event) = events.next().await {
                let operation = match event {
                    StreamEvent::Processed { operation, .. } => operation,
                    StreamEvent::Space { members, .. } => {
                        // Who is in a space reaches whoever is subscribed to
                        // its topic; it is shown only to those in it.
                        if space.joined.lock().await.is_some() {
                            space.show_members(members);
                        }
                        continue;
                    }
                    _ => continue,
                };
                let header = operation.processed().header();
                // Left unacknowledged, so it comes again at the next start.
                if let Err(error) = take_in(&store, space.topic, header, operation.message()) {
                    let (hash, topic_id) = (header.hash(), space.topic);
                    eprintln!("Could not take in {hash} of {topic_id}: {error}");
                    continue;
                }
                // Whoever wrote in the tool may be online now.
                if let Some(peers) = &peers {
                    peers.meet(header.verifying_key).await;
                }
                if let Err(error) = operation.ack().await {
                    eprintln!("Could not acknowledge {}: {error}", header.hash());
                }
            }
        });
        receiving.abort_handle()
    }

    pub(crate) async fn close(&self) {
        for open in self.open_spaces.take_all().await {
            open.close().await;
        }
    }
}

/// One of the tool's own private topics, while this device syncs it: read
/// and written like one in the open once this device is in it, and the only
/// kind of topic that has members.
pub struct SpaceTopic {
    spaces: Arc<ToolSpaces>,
    open: Arc<OpenSpace<Envelope>>,
    logs: TopicLogs,
}

impl Deref for SpaceTopic {
    type Target = TopicLogs;

    fn deref(&self) -> &Self::Target {
        &self.logs
    }
}

impl SpaceTopic {
    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here, so
    /// whoever reads right after sees it. Refused until the author's version
    /// with the rules of the bundle this device runs has arrived. Every blob
    /// it names must be on this device, stored for this topic: encrypted to
    /// its space.
    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, ToolNodeError> {
        let spaces = &self.spaces;
        spaces.blobs.has_all(&blobs).await?;
        for blob in &blobs {
            let stored = spaces.store.stored_blobs.get(blob)?;
            if stored.and_then(|stored| stored.private_topic) != Some(self.id) {
                return Err(publish_error(not_stored_for_private_topic(blob)));
            }
        }
        let envelope = draft(&spaces.store, &spaces.me, &self.id, op_type, payload, blobs)?;
        let header = {
            let _one_at_a_time = self.open.publishing.lock().await;
            let header = self.open.publish(envelope.clone()).await?;
            take_in(&spaces.store, self.id, &header, &envelope)?;
            header
        };
        spaces.relay.nudge();
        Ok(header.hash().to_hex())
    }

    /// Sends a short-lived message to whoever has the tool open on the
    /// topic: only members who may write in it can.
    pub async fn send_ephemeral(
        &self,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let ephemeral = &self.spaces.ephemeral;
        let space = Some(&*self.open.space);
        let body = ephemeral.outgoing(&self.id, space, message_type, payload)?;
        self.open.send_ephemeral(body).await
    }

    /// Who is in the private topic, as it changes. Empty until this device
    /// is in it.
    pub fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.open.space.members.subscribe()
    }

    /// Adds whoever this key bundle belongs to; `access` is "read", "write"
    /// or "manage".
    pub async fn add_member(
        &self,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, ToolNodeError> {
        let access = access_level(access)
            .ok_or_else(|| space_error(format!("{access} is not read, write or manage")))?;
        let bytes = from_hex(key_bundle).ok_or_else(|| space_error("that is not a key bundle"))?;
        let member = p2panda::spaces::Member::from_bytes(&bytes).map_err(space_error)?;
        let member_id = member.id();
        self.spaces
            .p2panda
            .register_member(member)
            .await
            .map_err(space_error)?;
        let space = &self.open.space;
        space
            .joined()
            .await?
            .add(member_id, access)
            .await
            .map_err(space_error)?;
        space.refresh_members().await;
        self.spaces.relay.nudge();
        Ok(member_id.to_hex())
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(&self, member: &str) -> Result<(), ToolNodeError> {
        let member = p2panda_core::identity::VerifyingKey::from_str(member).map_err(space_error)?;
        let space = &self.open.space;
        space
            .joined()
            .await?
            .remove(member)
            .await
            .map_err(space_error)?;
        space.refresh_members().await;
        self.spaces.relay.nudge();
        Ok(())
    }
}
