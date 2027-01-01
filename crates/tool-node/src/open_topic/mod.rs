mod blob_crypto;
mod group;
mod judging;
mod membership;
mod open;
mod public_group;
mod registry;

pub(crate) use group::SyncingGroup;
pub(crate) use judging::{Judge, Verdict, ingest_judged_operations};
pub(crate) use membership::{Group, Membership, access_level};
pub(crate) use open::{SyncingOpenTopic, publish_unencrypted};
pub(crate) use public_group::{CouldWrite, PublicGroup, import_one, sign_group_creation};
pub(crate) use registry::OpenTopics;

use std::fmt::Debug;

use p2panda::{
    operation::Header,
    streams::{EphemeralStreamPublisher, EphemeralStreamSubscription, StreamPublisher},
};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use tokio::sync::MutexGuard;
use tokio_util::task::AbortOnDropHandle;
use tool::{Author, TopicId};

use crate::{Envelope, ToolNodeError};

pub(crate) trait Payload:
    Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

impl<M> Payload for M where
    M: Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

pub(crate) type Task = AbortOnDropHandle<()>;

pub(crate) fn spawn(task: impl Future<Output = ()> + Send + 'static) -> Task {
    AbortOnDropHandle::new(tokio::spawn(task))
}

/// Nobody else publishes in the topic until this is dropped, so this device's
/// operations are ingested in the order of its log.
pub(crate) struct Published<'a> {
    pub header: Header,
    pub publishing_lock: MutexGuard<'a, ()>,
}

/// Raw bytes, since p2panda's subscription stalls on anything that does not
/// decode into the type it expects.
pub(crate) type EphemeralPublisher = EphemeralStreamPublisher<ByteBuf>;
pub(crate) type EphemeralSubscription = EphemeralStreamSubscription<ByteBuf>;

/// Apart from the topic's own, so short-lived messages never mix with the
/// operations synced on it.
fn gossip_topic(topic_id: &TopicId) -> p2panda::Topic {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ephemeral");
    hasher.update(topic_id.as_bytes());
    p2panda::Topic::from(*hasher.finalize().as_bytes())
}

pub(crate) async fn ephemeral_stream(
    p2panda: &p2panda::Node,
    topic_id: &TopicId,
) -> Result<(EphemeralPublisher, EphemeralSubscription), ToolNodeError> {
    p2panda
        .ephemeral_stream::<ByteBuf>(gossip_topic(topic_id))
        .await
        .map_err(ToolNodeError::spawn)
}

pub(crate) enum SyncingTopic {
    Open(SyncingOpenTopic<Envelope>),
    Group(SyncingGroup),
}

pub(crate) struct OpenTopic {
    pub id: TopicId,
    pub syncing: SyncingTopic,
    pub ephemeral: EphemeralPublisher,
    pub _tasks: Vec<Task>,
}

impl OpenTopic {
    pub(crate) fn membership(&self) -> Option<&Membership> {
        match &self.syncing {
            SyncingTopic::Open(_) => None,
            SyncingTopic::Group(group) => Some(&group.membership),
        }
    }

    pub(crate) fn gave_up_joining(&self) -> bool {
        self.membership().is_some_and(Membership::gave_up_joining)
    }

    pub(crate) fn importer(&self) -> StreamPublisher<Envelope> {
        match &self.syncing {
            SyncingTopic::Open(open) => open.importer(),
            SyncingTopic::Group(group) => group.importer(),
        }
    }

    pub(crate) async fn publish(
        &self,
        envelope: Envelope,
        me: &Author,
    ) -> Result<Published<'_>, ToolNodeError> {
        match &self.syncing {
            SyncingTopic::Open(open) => open.publish(envelope).await,
            SyncingTopic::Group(group) => group.publish(envelope, me).await,
        }
    }

    pub(crate) async fn send_ephemeral(&self, body: Vec<u8>) -> Result<(), ToolNodeError> {
        self.ephemeral
            .publish(ByteBuf::from(body))
            .await
            .map_err(ToolNodeError::publish)
    }

    /// Ends p2panda's sync of the topic, so it can be opened again at once.
    pub(crate) async fn close(&self) {
        match &self.syncing {
            SyncingTopic::Open(open) => open.close().await,
            SyncingTopic::Group(group) => group.close().await,
        }
    }
}
