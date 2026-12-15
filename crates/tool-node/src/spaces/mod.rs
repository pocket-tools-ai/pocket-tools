pub(crate) mod blob_crypto;
mod open_space;

pub(crate) use open_space::{OpenSpace, OpenSpaces};

use p2panda::spaces::{AccessLevel, ActorId, Space};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard, broadcast, watch};

use std::{str::FromStr, sync::Arc, time::Duration};

use tool::api::Member;

use crate::{Envelope, StoreError, ToolNode, ToolNodeError, Topic, TopicId, open_topic::Payload};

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

impl ToolNode {
    /// Starts a private topic of this type, with this device as its first
    /// member, able to add others. p2panda gives it its ref.
    pub async fn create_space(&self, topic_type: &str) -> Result<Topic, ToolNodeError> {
        if !self.store.operations.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()).into());
        }
        let (created, events) = self
            .p2panda
            .create_space::<Envelope>()
            .await
            .map_err(space_error)?;
        let topic = self
            .store
            .operations
            .space(topic_type, TopicId::from(*created.id().as_bytes()))?;
        let space = Arc::new(PrivateSpace::new(topic.id, self.members_changed.clone()));
        let (ephemeral, listening) = self
            .ephemeral
            .listen(&self.p2panda, &topic, Some(space.clone()))
            .await?;
        let opening = async {
            Ok(OpenSpace::created(
                space,
                created,
                events,
                self.takes_in(topic.id),
                self.logs.clone(),
                ephemeral,
                listening,
            )
            .await)
        };
        let open = self.spaces.get_or_open(topic.id, opening).await?;
        self.relay_topic(topic.id, open.importer());
        Ok(topic)
    }

    /// Subscribes to the private topic someone shared, pending until someone in it
    /// adds this device.
    pub async fn join_space(
        &self,
        topic_type: &str,
        topic_id: TopicId,
    ) -> Result<Topic, ToolNodeError> {
        let topic = self.store.operations.space(topic_type, topic_id)?;
        self.open_topic(&topic).await?;
        Ok(topic)
    }

    /// Starts syncing a private topic someone shared, unless it is open
    /// already: pending until someone in it adds this device.
    pub(crate) async fn wait_to_join(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        let opening = async {
            let space = Arc::new(PrivateSpace::new(topic.id, self.members_changed.clone()));
            let (ephemeral, listening) = self
                .ephemeral
                .listen(&self.p2panda, topic, Some(space.clone()))
                .await?;
            let open = OpenSpace::wait_to_join(
                &self.p2panda,
                space,
                self.takes_in(topic.id),
                self.logs.clone(),
                ephemeral,
                listening,
            )
            .await?;
            self.relay_topic(topic.id, open.importer());
            Ok(open)
        };
        self.spaces.get_or_open(topic.id, opening).await?;
        Ok(())
    }

    async fn open_space(
        &self,
        topic_id: &TopicId,
    ) -> Result<Arc<OpenSpace<Envelope>>, ToolNodeError> {
        if let Some(open) = self.spaces.get(topic_id).await {
            return Ok(open);
        }
        Err(match self.topics.get(topic_id).await {
            Some(_) => space_error(format!("{topic_id} is not private")),
            None => StoreError::UnknownTopic(topic_id.to_string()).into(),
        })
    }

    /// What someone else needs to add this device to a private topic.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        // The bundle is made when the node starts, and may not be ready yet.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match self.p2panda.me().await {
                Ok(me) => return Ok(to_hex(&me.to_bytes())),
                Err(error) if tokio::time::Instant::now() > deadline => {
                    return Err(space_error(error));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    /// Adds whoever this key bundle belongs to; `access` is "read", "write"
    /// or "manage".
    pub async fn add_member(
        &self,
        topic_id: &TopicId,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, ToolNodeError> {
        let access = access_level(access)
            .ok_or_else(|| space_error(format!("{access} is not read, write or manage")))?;
        let bytes = from_hex(key_bundle).ok_or_else(|| space_error("that is not a key bundle"))?;
        let member = p2panda::spaces::Member::from_bytes(&bytes).map_err(space_error)?;
        let member_id = member.id();
        self.p2panda
            .register_member(member)
            .await
            .map_err(space_error)?;
        let open = self.open_space(topic_id).await?;
        open.space
            .joined()
            .await?
            .add(member_id, access)
            .await
            .map_err(space_error)?;
        open.space.refresh_members().await;
        self.nudge_relay();
        Ok(member_id.to_hex())
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(
        &self,
        topic_id: &TopicId,
        member: &str,
    ) -> Result<(), ToolNodeError> {
        let member = p2panda_core::identity::VerifyingKey::from_str(member).map_err(space_error)?;
        let open = self.open_space(topic_id).await?;
        open.space
            .joined()
            .await?
            .remove(member)
            .await
            .map_err(space_error)?;
        open.space.refresh_members().await;
        self.nudge_relay();
        Ok(())
    }

    /// Each private topic whose members change, from now on.
    pub fn members_changed(&self) -> broadcast::Receiver<TopicId> {
        self.members_changed.subscribe()
    }

    /// Who is in the private topic, as it changes. Empty until this device is in it.
    pub async fn members(
        &self,
        topic_id: &TopicId,
    ) -> Result<watch::Receiver<Vec<Member>>, ToolNodeError> {
        Ok(self.open_space(topic_id).await?.space.members.subscribe())
    }
}
