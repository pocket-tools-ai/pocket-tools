use p2panda::spaces::{AccessLevel, ActorId, Space};
use serde::Serialize;
use tokio::sync::{Mutex, watch};

use std::{str::FromStr, sync::Arc, time::Duration};

use p2panda::spaces::Member;

use crate::{
    NodeError, Subscription, ToolNode, ToolNodeError, Topic, TopicId, p2panda_topic,
    processors::Envelope, space_error,
};

/// Someone in a private topic, and what they may do there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SpaceMember {
    pub member: String,
    pub access: String,
}

/// A private topic as this device is subscribed to it: p2panda's space once this
/// device is in it, and who else is.
#[derive(Default)]
pub(crate) struct PrivateSpace {
    pub joined: Mutex<Option<Space<Envelope>>>,
    pub members: watch::Sender<Vec<SpaceMember>>,
}

impl PrivateSpace {
    pub fn joined(space: Space<Envelope>) -> Self {
        PrivateSpace {
            joined: Mutex::new(Some(space)),
            members: watch::Sender::default(),
        }
    }

    pub fn show_members(&self, members: impl IntoIterator<Item = (ActorId, AccessLevel)>) {
        let mut members: Vec<SpaceMember> = members
            .into_iter()
            .map(|(member, access)| SpaceMember {
                member: member.to_hex(),
                access: access_name(access).to_string(),
            })
            .collect();
        members.sort_by(|a, b| a.member.cmp(&b.member));
        self.members.send_if_modified(|shown| {
            let changed = *shown != members;
            *shown = members;
            changed
        });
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
        if !self.store.is_private(topic_type) {
            return Err(NodeError::PublicTopicType(topic_type.to_string()).into());
        }
        let (created, subscription) = self
            .p2panda
            .create_space::<Envelope>()
            .await
            .map_err(space_error)?;
        let topic = self
            .store
            .space(topic_type, TopicId::from(*created.id().as_bytes()))?;
        let p2panda_topic = p2panda_topic(&topic.id);
        let importer = created.publisher().clone();
        let space = Arc::new(PrivateSpace::joined(created));
        space.refresh_members().await;
        self.subscriptions
            .lock()
            .await
            .insert(topic.id, Subscription::Space(space.clone()));
        self.listen_ephemeral(&topic, Some(space.clone())).await?;
        self.take_in(&topic.id, subscription, Some(space)).await;
        self.take_in_from_mailboxes(p2panda_topic, importer).await?;
        Ok(topic)
    }

    /// Subscribes to the private topic someone shared, pending until someone in it
    /// adds this device.
    pub async fn join_space(
        &self,
        topic_type: &str,
        topic_id: TopicId,
    ) -> Result<Topic, ToolNodeError> {
        let topic = self.store.space(topic_type, topic_id)?;
        self.subscribe(&topic).await?;
        Ok(topic)
    }

    async fn private_space(&self, topic_id: &TopicId) -> Result<Arc<PrivateSpace>, ToolNodeError> {
        match self.subscriptions.lock().await.get(topic_id) {
            Some(Subscription::Space(space)) => Ok(space.clone()),
            Some(Subscription::Topic(_)) => Err(space_error(format!("{topic_id} is not private"))),
            None => Err(NodeError::UnknownTopic(topic_id.to_string()).into()),
        }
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
        let member = Member::from_bytes(&bytes).map_err(space_error)?;
        let member_id = member.id();
        self.p2panda
            .register_member(member)
            .await
            .map_err(space_error)?;
        let space = self.private_space(topic_id).await?;
        {
            let joined = space.joined.lock().await;
            let joined = joined
                .as_ref()
                .ok_or_else(|| space_error("this device is not in that topic yet"))?;
            joined.add(member_id, access).await.map_err(space_error)?;
        }
        space.refresh_members().await;
        self.mailboxes
            .request_sync(Some(p2panda_topic(topic_id)))
            .await;
        Ok(member_id.to_hex())
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(
        &self,
        topic_id: &TopicId,
        member: &str,
    ) -> Result<(), ToolNodeError> {
        let member = p2panda_core::identity::VerifyingKey::from_str(member).map_err(space_error)?;
        let space = self.private_space(topic_id).await?;
        {
            let joined = space.joined.lock().await;
            let joined = joined
                .as_ref()
                .ok_or_else(|| space_error("this device is not in that topic yet"))?;
            joined.remove(member).await.map_err(space_error)?;
        }
        space.refresh_members().await;
        self.mailboxes
            .request_sync(Some(p2panda_topic(topic_id)))
            .await;
        Ok(())
    }

    /// Who is in the private topic, as it changes. Empty until this device is in it.
    pub async fn members(
        &self,
        topic_id: &TopicId,
    ) -> Result<watch::Receiver<Vec<SpaceMember>>, ToolNodeError> {
        Ok(self.private_space(topic_id).await?.members.subscribe())
    }
}
