//! The tool's own topics: the ones its rules name, which the tool reads and
//! writes through its calls.

use std::sync::Arc;

use futures::StreamExt;
use p2panda::{spaces::SpaceSubscription, streams::StreamEvent};
use p2panda_store::SqliteStore;
use serde_json::Value;
use tokio::sync::{broadcast, watch};
use tool::{
    Author, BlobHash, OpHash, TopicId,
    api::{Access, Member},
};
use tool_store::{StoreError, ToolStore, Topic};

use crate::{
    Blobs, Envelope, NodeEvent, ToolNodeError,
    envelope::{ingest_envelope, validated_envelope_to_publish},
    ephemeral::receive_ephemeral_messages,
    ingest::{ingest_arriving_operations, publish_and_ingest},
    open_topic::{
        EphemeralPublisher, EphemeralSubscription, Membership, OpenTopic, OpenTopics,
        SyncingPrivateTopic, SyncingPublicTopic, SyncingTopic, Task, access_level,
        ephemeral_stream, spawn,
    },
    p2panda_ids::{author, verifying_key},
};

pub(crate) struct ToolTopics {
    pub(crate) open_topics: OpenTopics,
    pub(crate) p2panda: Arc<p2panda::Node>,
    /// p2panda's own store of the tool's logs, as signed.
    pub(crate) logs: SqliteStore,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) me: Author,
    pub(crate) events: broadcast::Sender<NodeEvent>,
}

impl ToolTopics {
    pub(crate) async fn open(self: &Arc<Self>, topic: &Topic) -> Result<ToolTopic, ToolNodeError> {
        let id = topic.id();
        let current = self.open_topics.get(&id);
        if current.is_some_and(|open| open.gave_up_joining()) {
            self.close(&id).await;
        }
        let opening = async {
            match topic {
                Topic::Public { .. } => self.open_public(topic).await,
                Topic::Space { .. } => self.open_private(topic).await,
            }
        };
        let open = self.open_topics.get_or_open(id, opening).await?;
        Ok(self.handle(open))
    }

    async fn open_public(&self, topic: &Topic) -> Result<OpenTopic, ToolNodeError> {
        let id = topic.id();
        let (public, operations) = SyncingPublicTopic::open(&self.p2panda, id).await?;
        let ingesting =
            ingest_arriving_operations(self.store.clone(), id, operations, ingest_envelope);
        let (ephemeral, ephemeral_messages) = ephemeral_stream(&self.p2panda, &id).await?;
        let receiving_ephemeral = receive_ephemeral_messages(
            self.store.clone(),
            self.me,
            self.events.clone(),
            topic.clone(),
            ephemeral_messages,
        );
        Ok(OpenTopic {
            id,
            syncing: SyncingTopic::Public(public),
            ephemeral,
            _tasks: vec![ingesting, receiving_ephemeral],
        })
    }

    async fn open_private(&self, topic: &Topic) -> Result<OpenTopic, ToolNodeError> {
        let id = topic.id();
        let ephemeral = ephemeral_stream(&self.p2panda, &id).await?;
        let (private, operations) =
            SyncingPrivateTopic::open(&self.p2panda, id, self.logs.clone()).await?;
        Ok(self.handle_incoming_of_private(topic, private, operations, ephemeral))
    }

    pub(crate) async fn create_private(
        self: &Arc<Self>,
        topic_type: &str,
    ) -> Result<ToolTopic, ToolNodeError> {
        if !self.store.topics.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()).into());
        }
        let (id, private, operations) =
            SyncingPrivateTopic::create(&self.p2panda, self.logs.clone()).await?;
        let ephemeral = ephemeral_stream(&self.p2panda, &id).await?;
        let topic = self
            .store
            .topics
            .subscribe_to_private_topic(topic_type, id)?;
        let open = self.handle_incoming_of_private(&topic, private, operations, ephemeral);
        let open = self.open_topics.get_or_open(id, async { Ok(open) }).await?;
        Ok(self.handle(open))
    }

    fn handle_incoming_of_private(
        &self,
        topic: &Topic,
        private: SyncingPrivateTopic,
        operations: SpaceSubscription<Envelope>,
        (ephemeral, ephemeral_messages): (EphemeralPublisher, EphemeralSubscription),
    ) -> OpenTopic {
        let id = topic.id();
        let membership = private.membership.clone();
        let operations = operations.inspect(move |event| {
            if let StreamEvent::Space { members, .. } = event {
                membership.set_members_if_joined(members.clone());
            }
        });
        let ingesting =
            ingest_arriving_operations(self.store.clone(), id, operations, ingest_envelope);
        let membership = private.membership.clone();
        let from_who_may_write =
            tokio_stream::StreamExt::filter(ephemeral_messages, move |gossiped| {
                membership.may_write(&author(&gossiped.author()))
            });
        let receiving_ephemeral = receive_ephemeral_messages(
            self.store.clone(),
            self.me,
            self.events.clone(),
            topic.clone(),
            from_who_may_write,
        );
        let sending_member_changes = self.send_member_changes(id, private.membership.members());
        OpenTopic {
            id,
            syncing: SyncingTopic::Private(private),
            ephemeral,
            _tasks: vec![ingesting, sending_member_changes, receiving_ephemeral],
        }
    }

    fn send_member_changes(&self, id: TopicId, mut members: watch::Receiver<Vec<Member>>) -> Task {
        let events = self.events.clone();
        spawn(async move {
            // This device may have been let in before this starts, which
            // counts as a change too.
            let mut last_sent = Vec::new();
            loop {
                let now = members.borrow_and_update().clone();
                if now != last_sent {
                    last_sent = now;
                    // Nobody may be listening.
                    let _ = events.send(NodeEvent::MembersChanged(id));
                }
                if members.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    pub(crate) fn get(self: &Arc<Self>, topic_id: &TopicId) -> Option<ToolTopic> {
        let open = self.open_topics.get(topic_id)?;
        Some(self.handle(open))
    }

    fn handle(self: &Arc<Self>, open: Arc<OpenTopic>) -> ToolTopic {
        ToolTopic {
            topics: self.clone(),
            open,
        }
    }

    pub(crate) async fn close(&self, topic_id: &TopicId) {
        if let Some(open) = self.open_topics.remove(topic_id) {
            open.close().await;
        }
    }

    pub(crate) async fn close_all(&self) {
        for open in self.open_topics.remove_all() {
            open.close().await;
        }
    }
}

/// One of the tool's own topics, while this device syncs it. Only a private
/// one has members: in a public one, what is about them fails.
pub struct ToolTopic {
    topics: Arc<ToolTopics>,
    open: Arc<OpenTopic>,
}

impl ToolTopic {
    pub fn id(&self) -> TopicId {
        self.open.id
    }

    pub fn is_private(&self) -> bool {
        self.open.membership().is_some()
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been ingested here, so
    /// whoever reads right after sees it. Refused until the author's version
    /// with the rules of the bundle this device runs has arrived. Every blob
    /// it names must be on this device and, in a private topic, stored for it.
    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, ToolNodeError> {
        let topics = &self.topics;
        let id = self.id();
        topics.blobs.has_all(&blobs).await?;
        if self.is_private() {
            self.check_stored_for_this_topic(&blobs)?;
        }
        let envelope =
            validated_envelope_to_publish(&topics.store, &topics.me, &id, op_type, payload, blobs)?;
        let publishing = self.open.publish(envelope.clone());
        publish_and_ingest(&topics.store, &id, &envelope, ingest_envelope, publishing).await
    }

    /// Any other blob is not encrypted, or not for these members.
    fn check_stored_for_this_topic(&self, blobs: &[BlobHash]) -> Result<(), ToolNodeError> {
        for blob in blobs {
            let stored = self.topics.store.stored_blobs.get(blob)?;
            if stored.and_then(|stored| stored.private_topic) != Some(self.id()) {
                return Err(ToolNodeError::NotStoredForPrivateTopic(*blob));
            }
        }
        Ok(())
    }

    pub(crate) fn check_may_write(&self) -> Result<(), ToolNodeError> {
        let Some(membership) = self.open.membership() else {
            return Ok(());
        };
        membership.joined_space()?;
        if !membership.may_write(&self.topics.me) {
            return Err(ToolNodeError::MayNotWrite);
        }
        Ok(())
    }

    /// Sends a short-lived message to whoever has the tool open on the topic.
    pub async fn send_ephemeral(
        &self,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let topics = &self.topics;
        let body = topics
            .store
            .outgoing_ephemeral(&self.id(), message_type, payload)?;
        let membership = self.open.membership();
        if membership.is_some_and(|membership| !membership.may_write(&topics.me)) {
            return Err(ToolNodeError::MayNotSend);
        }
        self.open.send_ephemeral(body).await
    }

    pub(crate) fn membership(&self) -> Result<&Membership, ToolNodeError> {
        self.open
            .membership()
            .ok_or_else(|| ToolNodeError::NotPrivate(self.id()))
    }

    /// For whoever opens the node only to write in a private topic this device
    /// was already in: it is in it again a moment after the node opens, and
    /// until then what it publishes is refused.
    pub async fn wait_until_joined(&self) -> Result<(), ToolNodeError> {
        self.membership()?.wait_until_joined().await?;
        Ok(())
    }

    /// Empty until this device is in the topic.
    pub fn members(&self) -> Result<watch::Receiver<Vec<Member>>, ToolNodeError> {
        Ok(self.membership()?.members())
    }

    /// Adds whoever this key bundle belongs to, and says who that is.
    pub async fn add_member(
        &self,
        key_bundle: &str,
        access: Access,
    ) -> Result<Author, ToolNodeError> {
        let membership = self.membership()?;
        let bytes = hex::decode(key_bundle).map_err(|_| ToolNodeError::NotAKeyBundle)?;
        let member = p2panda::spaces::Member::from_bytes(&bytes)
            .map_err(|_| ToolNodeError::NotAKeyBundle)?;
        let member_id = member.id();
        self.topics
            .p2panda
            .register_member(member)
            .await
            .map_err(ToolNodeError::space)?;
        membership
            .joined_space()?
            .add(member_id, access_level(access))
            .await
            .map_err(ToolNodeError::space)?;
        membership.refresh_members().await;
        Ok(author(&member_id))
    }

    /// What is written from then on is out of the member's reach.
    pub async fn remove_member(&self, member: &Author) -> Result<(), ToolNodeError> {
        let membership = self.membership()?;
        let member = verifying_key(member).ok_or(ToolNodeError::NobodysKey(*member))?;
        membership
            .joined_space()?
            .remove(member)
            .await
            .map_err(ToolNodeError::space)?;
        membership.refresh_members().await;
        Ok(())
    }
}
