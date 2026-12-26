//! The tool's own private topics: the ones its rules mark private, which
//! only their members read and write.

mod blob_crypto;
mod open_space;

pub(crate) use open_space::OpenSpace;

use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use futures::StreamExt;
use p2panda::{
    spaces::{AccessLevel, ActorId, Space, SpaceSubscription},
    streams::StreamEvent,
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use tokio::sync::{broadcast, watch};
use tool::{
    Author, BlobHash, OpHash,
    api::{Access, Member},
};
use tool_store::{StoreError, ToolStore, Topic};

use crate::{
    Blobs, Envelope, NodeEvent, ToolNodeError, TopicId,
    envelope::{ingest_envelope, validated_envelope_to_publish},
    ephemeral::receive_ephemeral_messages,
    ingest::{ingest_arriving_operations, publish_and_ingest},
    open_topic::{EphemeralSubscription, SyncingTopics, Task, spawn},
    p2panda_ids::{author, verifying_key},
};

/// A private topic as this device is subscribed to it: p2panda's space once this
/// device is in it, and who else is.
pub(crate) struct PrivateSpace {
    pub topic: TopicId,
    joined: OnceLock<Space<Envelope>>,
    could_not_join: AtomicBool,
    pub members: watch::Sender<Vec<Member>>,
}

impl PrivateSpace {
    pub fn new(topic: TopicId) -> Self {
        PrivateSpace {
            topic,
            joined: OnceLock::new(),
            could_not_join: AtomicBool::new(false),
            members: watch::Sender::default(),
        }
    }

    /// p2panda's space, once this device is in it.
    pub fn joined(&self) -> Result<&Space<Envelope>, ToolNodeError> {
        self.joined.get().ok_or(ToolNodeError::NotInTopicYet)
    }

    /// As `joined`, once this device is in it: also in a space it was in
    /// before, that takes a moment each time the node opens.
    pub async fn wait_until_joined(
        &self,
        limit: Duration,
    ) -> Result<&Space<Envelope>, ToolNodeError> {
        const CHECK_EVERY: Duration = Duration::from_millis(20);
        let deadline = tokio::time::Instant::now() + limit;
        loop {
            let joined = self.joined();
            let is_over = self.gave_up_joining() || tokio::time::Instant::now() >= deadline;
            if joined.is_ok() || is_over {
                return joined;
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    }

    pub async fn let_in(&self, space: Space<Envelope>) {
        // A device is let into a space once.
        let _ = self.joined.set(space);
        self.refresh_members().await;
    }

    /// p2panda gave up waiting for this device to be let in: it waits again
    /// only once the space is opened again.
    pub fn could_not_join(&self) {
        self.could_not_join.store(true, Ordering::Relaxed);
    }

    fn gave_up_joining(&self) -> bool {
        self.could_not_join.load(Ordering::Relaxed)
    }

    pub fn show_members(&self, members: impl IntoIterator<Item = (ActorId, AccessLevel)>) {
        let mut members: Vec<Member> = members
            .into_iter()
            .filter_map(|(member, level)| {
                Some(Member {
                    member: author(&member),
                    access: access(level)?,
                })
            })
            .collect();
        members.sort_by_key(|member| member.member);
        self.members.send_if_modified(|shown| {
            let changed = *shown != members;
            *shown = members;
            changed
        });
    }

    /// Whether they are a member who may write in it, which is also who may
    /// send its short-lived messages.
    pub fn may_write(&self, author: &Author) -> bool {
        let members = self.members.borrow();
        members
            .iter()
            .any(|member| member.member == *author && member.access.may_write())
    }

    pub async fn refresh_members(&self) {
        if let Some(space) = self.joined.get()
            && let Ok(members) = space.members().await
        {
            self.show_members(members);
        }
    }
}

/// Nothing for whoever only holds the topic's operations without reading
/// them: no tool lets anyone in like that, and they are not among its
/// members as a tool sees them.
fn access(level: AccessLevel) -> Option<Access> {
    match level {
        AccessLevel::Pull => None,
        AccessLevel::Read => Some(Access::Read),
        AccessLevel::Write => Some(Access::Write),
        AccessLevel::Manage => Some(Access::Manage),
    }
}

fn access_level(access: Access) -> AccessLevel {
    match access {
        Access::Read => AccessLevel::Read,
        Access::Write => AccessLevel::Write,
        Access::Manage => AccessLevel::Manage,
    }
}

/// The tool's own private topics that this device syncs, with what it has
/// of them.
pub(crate) struct ToolSpaces {
    pub(crate) open_spaces: SyncingTopics<OpenSpace>,
    pub(crate) p2panda: Arc<p2panda::Node>,
    /// p2panda's own store of the tool's logs, as signed.
    pub(crate) logs: SqliteStore,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) me: Author,
    pub(crate) events: broadcast::Sender<NodeEvent>,
}

impl ToolSpaces {
    /// Starts a private topic of this type, with this device as its first
    /// member, able to add others. p2panda gives it its ref.
    pub(crate) async fn create(
        self: &Arc<Self>,
        topic_type: &str,
    ) -> Result<SpaceTopic, ToolNodeError> {
        if !self.store.topics.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()).into());
        }
        let (mut open, operations, ephemeral_messages) =
            OpenSpace::create(&self.p2panda, self.logs.clone()).await?;
        let topic = self
            .store
            .topics
            .subscribe_to_private_topic(topic_type, open.space.topic)?;
        self.attach_what_arrives(&mut open, &topic, operations, ephemeral_messages);
        let open = self
            .open_spaces
            .get_or_open(topic.id(), async { Ok(open) })
            .await?;
        Ok(self.handle(open))
    }

    /// Starts syncing a private topic someone shared, unless it is open
    /// already: pending until someone in it adds this device.
    pub(crate) async fn wait_to_join(
        self: &Arc<Self>,
        topic: &Topic,
    ) -> Result<SpaceTopic, ToolNodeError> {
        let id = topic.id();
        if self
            .open_spaces
            .get(&id)
            .is_some_and(|open| open.space.gave_up_joining())
        {
            self.close(&id).await;
        }
        let opening = async {
            let (mut open, operations, ephemeral_messages) =
                OpenSpace::wait_to_join(&self.p2panda, id, self.logs.clone()).await?;
            self.attach_what_arrives(&mut open, topic, operations, ephemeral_messages);
            Ok(open)
        };
        let open = self.open_spaces.get_or_open(id, opening).await?;
        Ok(self.handle(open))
    }

    pub(crate) fn get(self: &Arc<Self>, topic_id: &TopicId) -> Option<SpaceTopic> {
        let open = self.open_spaces.get(topic_id)?;
        Some(self.handle(open))
    }

    fn handle(self: &Arc<Self>, open: Arc<OpenSpace>) -> SpaceTopic {
        SpaceTopic {
            spaces: self.clone(),
            open,
        }
    }

    fn attach_what_arrives(
        &self,
        open: &mut OpenSpace,
        topic: &Topic,
        operations: SpaceSubscription<Envelope>,
        ephemeral_messages: EphemeralSubscription,
    ) {
        let space = open.space.clone();
        let shown = space.clone();
        let operations = operations.inspect(move |event| {
            // Who is in a space reaches whoever is subscribed to its topic;
            // it is shown only to those in it.
            if let StreamEvent::Space { members, .. } = event
                && shown.joined().is_ok()
            {
                shown.show_members(members.clone());
            }
        });
        open.attach(ingest_arriving_operations(
            self.store.clone(),
            topic.id(),
            operations,
            ingest_envelope,
        ));
        open.attach(self.tell_when_members_change(&space));
        let from_who_may_write =
            tokio_stream::StreamExt::filter(ephemeral_messages, move |gossiped| {
                space.may_write(&author(&gossiped.author()))
            });
        open.attach(receive_ephemeral_messages(
            self.store.clone(),
            self.me,
            self.events.clone(),
            topic.clone(),
            from_who_may_write,
        ));
    }

    fn tell_when_members_change(&self, space: &PrivateSpace) -> Task {
        let mut members = space.members.subscribe();
        let (topic, events) = (space.topic, self.events.clone());
        spawn(async move {
            // Nobody is in it as far as this device knows until it is let
            // in, which may be before this starts: what differs from that
            // is told too.
            let mut told = Vec::new();
            loop {
                let now = members.borrow_and_update().clone();
                if now != told {
                    told = now;
                    // Nobody may be listening.
                    let _ = events.send(NodeEvent::MembersChanged(topic));
                }
                if members.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    /// Stops syncing the space, if it is open.
    pub(crate) async fn close(&self, topic_id: &TopicId) {
        if let Some(open) = self.open_spaces.remove(topic_id) {
            open.close().await;
        }
    }

    pub(crate) async fn close_all(&self) {
        for open in self.open_spaces.take_all() {
            open.close().await;
        }
    }
}

/// One of the tool's own private topics, while this device syncs it: read
/// and written like one in the open once this device is in it, and the only
/// kind of topic that has members.
pub struct SpaceTopic {
    spaces: Arc<ToolSpaces>,
    open: Arc<OpenSpace>,
}

impl SpaceTopic {
    pub fn id(&self) -> TopicId {
        self.open.space.topic
    }

    /// For whoever opens the node only to write in a private topic this device
    /// was already in: it is in it again a moment after the node opens, and
    /// until then what it publishes is refused.
    pub async fn wait_until_joined(&self) -> Result<(), ToolNodeError> {
        let space = &self.open.space;
        space.wait_until_joined(blob_crypto::JOIN_WAIT).await?;
        Ok(())
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been ingested here, so
    /// whoever reads right after sees it. Refused until the author's version
    /// with the rules of the bundle this device runs has arrived. Every blob
    /// it names must be on this device, stored for this topic: encrypted to
    /// its space.
    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, ToolNodeError> {
        let spaces = &self.spaces;
        let id = self.id();
        spaces.blobs.has_all(&blobs).await?;
        for blob in &blobs {
            let stored = spaces.store.stored_blobs.get(blob)?;
            if stored.and_then(|stored| stored.private_topic) != Some(id) {
                return Err(ToolNodeError::NotStoredForPrivateTopic(*blob));
            }
        }
        let envelope =
            validated_envelope_to_publish(&spaces.store, &spaces.me, &id, op_type, payload, blobs)?;
        let publishing = self.open.publish(envelope.clone());
        publish_and_ingest(&spaces.store, &id, &envelope, ingest_envelope, publishing).await
    }

    /// Whether what this device publishes here would be accepted.
    pub(crate) fn check_may_write(&self) -> Result<(), ToolNodeError> {
        self.open.space.joined()?;
        if !self.open.space.may_write(&self.spaces.me) {
            return Err(ToolNodeError::MayNotWrite);
        }
        Ok(())
    }

    /// Sends a short-lived message to whoever has the tool open on the
    /// topic: only members who may write in it can.
    pub async fn send_ephemeral(
        &self,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let spaces = &self.spaces;
        let body = spaces
            .store
            .outgoing_ephemeral(&self.id(), message_type, payload)?;
        if !self.open.space.may_write(&spaces.me) {
            return Err(ToolNodeError::MayNotSend);
        }
        self.open.send_ephemeral(body).await
    }

    /// Who is in the private topic, as it changes. Empty until this device
    /// is in it.
    pub fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.open.space.members.subscribe()
    }

    /// Adds whoever this key bundle belongs to, and says who that is.
    pub async fn add_member(
        &self,
        key_bundle: &str,
        access: Access,
    ) -> Result<Author, ToolNodeError> {
        let bytes = hex::decode(key_bundle).map_err(|_| ToolNodeError::NotAKeyBundle)?;
        let member = p2panda::spaces::Member::from_bytes(&bytes)
            .map_err(|_| ToolNodeError::NotAKeyBundle)?;
        let member_id = member.id();
        self.spaces
            .p2panda
            .register_member(member)
            .await
            .map_err(ToolNodeError::space)?;
        let space = &self.open.space;
        space
            .joined()?
            .add(member_id, access_level(access))
            .await
            .map_err(ToolNodeError::space)?;
        space.refresh_members().await;
        Ok(author(&member_id))
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(&self, member: &Author) -> Result<(), ToolNodeError> {
        let member = verifying_key(member).ok_or(ToolNodeError::NobodysKey(*member))?;
        let space = &self.open.space;
        space
            .joined()?
            .remove(member)
            .await
            .map_err(ToolNodeError::space)?;
        space.refresh_members().await;
        Ok(())
    }
}
