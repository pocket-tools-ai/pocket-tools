//! The tool's own private topics: the ones its rules mark private, which
//! only their members read and write.

mod open_space;

pub(crate) use open_space::{OpenSpace, OpenSpaces};

use std::sync::{Arc, OnceLock};

use p2panda::{
    spaces::{AccessLevel, ActorId, Space, SpaceSubscription},
    streams::StreamEvent,
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use futures::StreamExt;
use tokio::sync::{broadcast, watch};
use tool::{
    Author, BlobHash, OpHash,
    api::{Member, not_stored_for_private_topic},
};
use tool_store::{StoreError, ToolStore, Topic};

use crate::{
    Blobs, Envelope, ToolNodeError, TopicId,
    envelope::draft,
    ephemeral::Ephemeral,
    open_topic::{Payload, publish_error},
    p2panda_ids::{author, verifying_key},
    relay::NodeRelay,
    take_in::{publish_and_take_in, take_in_what_arrives},
    topics::TopicLogs,
};

pub(crate) fn space_error(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Space(error.to_string())
}

/// A private topic as this device is subscribed to it: p2panda's space once this
/// device is in it, and who else is.
pub(crate) struct PrivateSpace<M: Payload> {
    pub topic: TopicId,
    joined: OnceLock<Space<M>>,
    pub members: watch::Sender<Vec<Member>>,
    /// The node's: told this topic each time its members change.
    members_changed: broadcast::Sender<TopicId>,
}

impl<M: Payload> PrivateSpace<M> {
    pub fn new(topic: TopicId, members_changed: broadcast::Sender<TopicId>) -> Self {
        PrivateSpace {
            topic,
            joined: OnceLock::new(),
            members: watch::Sender::default(),
            members_changed,
        }
    }

    /// p2panda's space, once this device is in it.
    pub fn joined(&self) -> Result<&Space<M>, ToolNodeError> {
        self.joined
            .get()
            .ok_or_else(|| space_error("this device is not in that topic yet"))
    }

    pub async fn let_in(&self, space: Space<M>) {
        // A device is let into a space once.
        let _ = self.joined.set(space);
        self.refresh_members().await;
    }

    pub fn show_members(&self, members: impl IntoIterator<Item = (ActorId, AccessLevel)>) {
        let mut members: Vec<Member> = members
            .into_iter()
            .map(|(member, access)| Member {
                member: author(&member),
                access: access_name(access).to_string(),
            })
            .collect();
        members.sort_by_key(|member| member.member);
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
        if let Some(space) = self.joined.get()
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
    pub(crate) ephemeral: Ephemeral,
    pub(crate) me: Author,
    pub(crate) members_changed: broadcast::Sender<TopicId>,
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
        let (mut open, operations, ephemeral_messages) = OpenSpace::create(
            &self.p2panda,
            self.logs.clone(),
            self.members_changed.clone(),
        )
        .await?;
        let topic = self.store.topics.space(topic_type, open.space.topic)?;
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
                logs: self.store.logs.clone(),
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
        open.attach(take_in_what_arrives(
            self.store.clone(),
            topic.id,
            operations,
        ));
        open.attach(
            self.ephemeral
                .listen(topic.clone(), Some(space), ephemeral_messages),
        );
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

impl SpaceTopic {
    pub fn id(&self) -> TopicId {
        self.logs.id
    }

    pub fn logs(&self) -> &TopicLogs {
        &self.logs
    }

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
    ) -> Result<OpHash, ToolNodeError> {
        let spaces = &self.spaces;
        let id = self.id();
        spaces.blobs.has_all(&blobs).await?;
        for blob in &blobs {
            let stored = spaces.store.stored_blobs.get(blob)?;
            if stored.and_then(|stored| stored.private_topic) != Some(id) {
                return Err(publish_error(not_stored_for_private_topic(blob)));
            }
        }
        let envelope = draft(&spaces.store, &spaces.me, &id, op_type, payload, blobs)?;
        let publishing = self.open.publish(envelope.clone());
        publish_and_take_in(
            &spaces.store,
            &spaces.relay,
            &id,
            &envelope,
            publishing,
        )
        .await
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
        let body = ephemeral.outgoing(&self.id(), space, message_type, payload)?;
        self.open.send_ephemeral(body).await
    }

    /// Who is in the private topic, as it changes. Empty until this device
    /// is in it.
    pub fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.open.space.members.subscribe()
    }

    /// Adds whoever this key bundle belongs to, and says who that is;
    /// `access` is "read", "write" or "manage".
    pub async fn add_member(
        &self,
        key_bundle: &str,
        access: &str,
    ) -> Result<Author, ToolNodeError> {
        let access = access_level(access)
            .ok_or_else(|| space_error(format!("{access} is not read, write or manage")))?;
        let bytes = hex::decode(key_bundle).map_err(|_| space_error("that is not a key bundle"))?;
        let member = p2panda::spaces::Member::from_bytes(&bytes).map_err(space_error)?;
        let member_id = member.id();
        self.spaces
            .p2panda
            .register_member(member)
            .await
            .map_err(space_error)?;
        let space = &self.open.space;
        space
            .joined()?
            .add(member_id, access)
            .await
            .map_err(space_error)?;
        space.refresh_members().await;
        self.spaces.relay.nudge();
        Ok(author(&member_id))
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(&self, member: &Author) -> Result<(), ToolNodeError> {
        let member = verifying_key(member)
            .ok_or_else(|| space_error(format!("{member} is nobody's key")))?;
        let space = &self.open.space;
        space
            .joined()?
            .remove(member)
            .await
            .map_err(space_error)?;
        space.refresh_members().await;
        self.spaces.relay.nudge();
        Ok(())
    }
}
