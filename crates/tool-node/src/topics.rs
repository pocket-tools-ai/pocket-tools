use std::{str::FromStr, sync::Arc};

use p2panda::spaces::SpaceSubscription;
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
        EphemeralPublisher, EphemeralSubscription, KnownGroup, Membership, OpenTopic, OpenTopics,
        SyncingGroup, SyncingOpenTopic, SyncingTopic, Task, access_level, ephemeral_stream, spawn,
    },
    p2panda_ids::{author, verifying_key},
};

pub(crate) struct ToolTopics {
    pub(crate) open_topics: OpenTopics,
    pub(crate) p2panda: Arc<p2panda::Node>,
    pub(crate) signed_logs: SqliteStore,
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
        let opening = Box::pin(async {
            match topic {
                Topic::Open { .. } => self.open_open_topic(topic).await,
                Topic::Group { .. } => self.open_group(topic).await,
            }
        });
        let open = self.open_topics.get_or_open(id, opening).await?;
        Ok(self.tool_topic_of(open))
    }

    async fn open_open_topic(&self, topic: &Topic) -> Result<OpenTopic, ToolNodeError> {
        let id = topic.id();
        let (open, operations) = SyncingOpenTopic::open(&self.p2panda, id).await?;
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
            syncing: SyncingTopic::Open(open),
            ephemeral,
            _tasks: vec![ingesting, receiving_ephemeral],
        })
    }

    async fn open_group(&self, topic: &Topic) -> Result<OpenTopic, ToolNodeError> {
        let id = topic.id();
        let ephemeral = ephemeral_stream(&self.p2panda, &id).await?;
        let opening = SyncingGroup::open(&self.p2panda, id, self.signed_logs.clone());
        let (group, operations) = Box::pin(opening).await?;
        Ok(self.handle_incoming_of_group(topic, group, operations, ephemeral))
    }

    pub(crate) async fn create_group(
        self: &Arc<Self>,
        topic_type: &str,
        group: NewGroup,
    ) -> Result<ToolTopic, ToolNodeError> {
        if !self.store.topics.is_group(topic_type)? {
            return Err(StoreError::OpenTopicType(topic_type.to_string()).into());
        }
        let logs = self.signed_logs.clone();
        let (id, syncing, operations) = match group {
            NewGroup::Private(id) => {
                let creating = SyncingGroup::create_private(&self.p2panda, id, logs);
                let (syncing, operations) = Box::pin(creating).await?;
                (id, syncing, operations)
            }
            NewGroup::Public => Box::pin(SyncingGroup::create_public(&self.p2panda, logs)).await?,
        };
        let ephemeral = ephemeral_stream(&self.p2panda, &id).await?;
        let topic = self.store.topics.subscribe_to_group(topic_type, id)?;
        let open = self.handle_incoming_of_group(&topic, syncing, operations, ephemeral);
        let open = self.open_topics.get_or_open(id, async { Ok(open) }).await?;
        Ok(self.tool_topic_of(open))
    }

    fn handle_incoming_of_group(
        &self,
        topic: &Topic,
        group: SyncingGroup,
        operations: SpaceSubscription<Envelope>,
        (ephemeral, ephemeral_messages): (EphemeralPublisher, EphemeralSubscription),
    ) -> OpenTopic {
        let id = topic.id();
        let ingesting = group.ingest_arriving(self.store.clone(), operations);
        let membership = group.membership.clone();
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
        let sending_member_changes = self.send_member_changes(id, group.membership.members());
        OpenTopic {
            id,
            syncing: SyncingTopic::Group(group),
            ephemeral,
            _tasks: vec![ingesting, sending_member_changes, receiving_ephemeral],
        }
    }

    fn send_member_changes(&self, id: TopicId, mut members: watch::Receiver<Vec<Member>>) -> Task {
        let events = self.events.clone();
        spawn(async move {
            // This device may have been let in before this starts, which is told
            // too.
            let mut last_sent = Vec::new();
            loop {
                let now = members.borrow_and_update().clone();
                if now != last_sent {
                    last_sent = now;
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
        Some(self.tool_topic_of(open))
    }

    fn tool_topic_of(self: &Arc<Self>, open: Arc<OpenTopic>) -> ToolTopic {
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

pub struct ToolTopic {
    topics: Arc<ToolTopics>,
    open: Arc<OpenTopic>,
}

impl ToolTopic {
    pub fn id(&self) -> TopicId {
        self.open.id
    }

    /// Waits a moment for a group that has not said yet.
    pub async fn is_private(&self) -> Result<bool, ToolNodeError> {
        let Some(membership) = self.open.membership() else {
            return Ok(false);
        };
        let known = membership.wait_until_known().await?;
        Ok(matches!(known, KnownGroup::Private(_)))
    }

    /// None while it has not said yet.
    pub(crate) fn is_known_private(&self) -> Option<bool> {
        let Some(membership) = self.open.membership() else {
            return Some(false);
        };
        let known = membership.known().ok()?;
        Some(matches!(known, KnownGroup::Private(_)))
    }

    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, ToolNodeError> {
        let topics = &self.topics;
        let id = self.id();
        self.check_can_name(&blobs).await?;
        let envelope =
            validated_envelope_to_publish(&topics.store, &topics.me, &id, op_type, payload, blobs)?;
        let publishing = Box::pin(self.open.publish(envelope.clone(), &topics.me));
        publish_and_ingest(&topics.store, &id, &envelope, ingest_envelope, publishing).await
    }

    /// As an app other than ours could: only the others' devices refuse it.
    #[cfg(feature = "testing")]
    pub async fn publish_without_being_a_member(
        &self,
        op_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let topics = &self.topics;
        let SyncingTopic::Group(group) = &self.open.syncing else {
            return Err(ToolNodeError::NotAGroup(self.id()));
        };
        let envelope = validated_envelope_to_publish(
            &topics.store,
            &topics.me,
            &self.id(),
            op_type,
            payload,
            Vec::new(),
        )?;
        group.publish_without_checking_membership(envelope).await
    }

    pub(crate) async fn check_can_name(&self, blobs: &[BlobHash]) -> Result<(), ToolNodeError> {
        self.topics.blobs.has_all(blobs).await?;
        if self.is_private().await? {
            self.check_stored_for_this_topic(blobs)?;
        }
        Ok(())
    }

    /// Any other blob is not encrypted, or not for these members.
    fn check_stored_for_this_topic(&self, blobs: &[BlobHash]) -> Result<(), ToolNodeError> {
        for blob in blobs {
            let stored = self.topics.store.stored_blobs.get(blob)?;
            if stored.and_then(|stored| stored.private_group) != Some(self.id()) {
                return Err(ToolNodeError::NotStoredForPrivateGroup(*blob));
            }
        }
        Ok(())
    }

    pub(crate) fn check_may_write(&self) -> Result<(), ToolNodeError> {
        let Some(membership) = self.open.membership() else {
            return Ok(());
        };
        membership.known()?;
        if !membership.may_write(&self.topics.me) {
            return Err(ToolNodeError::MayNotWrite);
        }
        Ok(())
    }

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
            .ok_or_else(|| ToolNodeError::NotAGroup(self.id()))
    }

    /// Even a private group this device was in before is joined again only a
    /// moment after the node opens, and until then publishing is refused.
    pub async fn wait_until_joined(&self) -> Result<(), ToolNodeError> {
        self.membership()?.wait_until_known().await?;
        Ok(())
    }

    /// Of a private group, empty until this device is in it.
    pub fn members(&self) -> Result<watch::Receiver<Vec<Member>>, ToolNodeError> {
        Ok(self.membership()?.members())
    }

    /// `member` is their key bundle or, in a public group, only their id too.
    pub async fn add_member(&self, member: &str, access: Access) -> Result<Author, ToolNodeError> {
        let membership = self.membership()?;
        let member: MemberToAdd = member.parse()?;
        let added = member.author();
        match (membership.known()?, member) {
            (KnownGroup::Public(group), _) => {
                let member = verifying_key(&added).ok_or(ToolNodeError::NobodysKey(added))?;
                Box::pin(group.add(member, access_level(access))).await?;
            }
            (KnownGroup::Private(space), MemberToAdd::KeyBundle(member)) => {
                let member_id = member.id();
                let registered = self.topics.p2panda.register_member(*member).await;
                registered.map_err(ToolNodeError::group)?;
                Box::pin(space.add(member_id, access_level(access)))
                    .await
                    .map_err(ToolNodeError::group)?;
            }
            (KnownGroup::Private(_), MemberToAdd::Id(_)) => {
                return Err(ToolNodeError::NeedsKeyBundle);
            }
        }
        membership.refresh_members().await;
        Ok(added)
    }

    /// In a private group, only what is written from then on is out of their reach.
    pub async fn remove_member(&self, member: &Author) -> Result<(), ToolNodeError> {
        let membership = self.membership()?;
        let member = verifying_key(member).ok_or(ToolNodeError::NobodysKey(*member))?;
        match membership.known()? {
            KnownGroup::Public(group) => Box::pin(group.remove(member)).await?,
            KnownGroup::Private(space) => {
                let removed = Box::pin(space.remove(member)).await;
                removed.map_err(ToolNodeError::group)?;
            }
        }
        membership.refresh_members().await;
        Ok(())
    }
}

pub(crate) enum NewGroup {
    Private(TopicId),
    /// Its id comes from what creates it.
    Public,
}

pub(crate) enum MemberToAdd {
    Id(Author),
    /// Also what a private group is encrypted for them with.
    KeyBundle(Box<p2panda::spaces::Member>),
}

impl MemberToAdd {
    pub(crate) fn author(&self) -> Author {
        match self {
            MemberToAdd::Id(id) => *id,
            MemberToAdd::KeyBundle(member) => author(&member.id()),
        }
    }
}

impl FromStr for MemberToAdd {
    type Err = ToolNodeError;

    fn from_str(text: &str) -> Result<Self, ToolNodeError> {
        if let Ok(id) = text.parse() {
            return Ok(MemberToAdd::Id(id));
        }
        let bytes = hex::decode(text).map_err(|_| ToolNodeError::NotAMemberToAdd)?;
        p2panda::spaces::Member::from_bytes(&bytes)
            .map(|member| MemberToAdd::KeyBundle(Box::new(member)))
            .map_err(|_| ToolNodeError::NotAMemberToAdd)
    }
}

/// Anyone may choose one: what matters is that nobody had it before.
pub(crate) fn new_private_group_id() -> TopicId {
    TopicId::from(*p2panda::Topic::random().as_bytes())
}
