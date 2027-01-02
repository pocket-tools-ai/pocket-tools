//! A topic with members. It is opened without knowing whether it is private:
//! what arrives says so. A public one begins with the operation its id is the
//! hash of. A private one is what p2panda calls a space, and lets this device in.

use std::{collections::HashMap, sync::Arc};

use p2panda::{
    Hash,
    operation::{ExtensionsVariantV1, Operation, SpacesHeaderArgs},
    spaces::{AccessLevel, ActorId, SpaceSubscription},
    streams::{ProcessedOperation, StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use tokio::sync::Mutex;
use tool::{Author, TopicId};
use tool_store::{StoreError, ToolStore};

use super::{
    Membership, Published, Task,
    judging::{Judge, Verdict, ingest_judged_operations},
    membership::Group,
    open::publish_unencrypted,
    public_group::{CouldWrite, PublicGroup, import_one, sign_group_creation},
    spawn,
};
use crate::{Envelope, ToolNodeError, envelope::ingest_envelope};

pub(crate) struct SyncingGroup {
    pub(crate) membership: Arc<Membership>,
    finder: PublicGroupFinder,
    publishing: Mutex<()>,
    importer: StreamPublisher<Envelope>,
    signed_logs: SqliteStore,
    _joining: Option<Task>,
}

#[derive(Clone)]
struct PublicGroupFinder {
    p2panda: Arc<p2panda::Node>,
    signed_logs: SqliteStore,
    topic_id: TopicId,
    importer: StreamPublisher<Envelope>,
    membership: Arc<Membership>,
}

impl PublicGroupFinder {
    /// Also tells `membership` who is in it now.
    async fn find_and_refresh_members(&self) -> Result<(), ToolNodeError> {
        if !self.membership.is_public() {
            let creation = Hash::from(*self.topic_id.as_bytes());
            let found =
                PublicGroup::find(&self.p2panda, &self.signed_logs, creation, &self.importer);
            let Some(group) = found.await? else {
                return Ok(());
            };
            self.membership.set_group(Group::Public(Arc::new(group)));
        }
        self.membership.refresh_members().await;
        Ok(())
    }
}

impl SyncingGroup {
    pub(crate) async fn create_private(
        p2panda: &Arc<p2panda::Node>,
        topic_id: TopicId,
        signed_logs: SqliteStore,
    ) -> Result<(Self, SpaceSubscription<Envelope>), ToolNodeError> {
        let creating = Box::pin(p2panda.create_space_with_id::<Envelope>(*topic_id.as_bytes()));
        let (created, operations) = creating.await.map_err(ToolNodeError::group)?;
        let importer = created.publisher().clone();
        let membership = Arc::new(Membership::default());
        membership.set_group(Group::Private(Arc::new(created)));
        membership.refresh_members().await;
        let syncing = Self::new(p2panda, topic_id, signed_logs, importer, membership, None);
        Ok((syncing, operations))
    }

    pub(crate) async fn create_public(
        p2panda: &Arc<p2panda::Node>,
        signed_logs: SqliteStore,
    ) -> Result<(TopicId, Self, SpaceSubscription<Envelope>), ToolNodeError> {
        let creation = sign_group_creation(p2panda).await?;
        let topic_id = TopicId::from(*creation.hash.as_bytes());
        let (syncing, operations) = Self::open(p2panda, topic_id, signed_logs).await?;
        import_one(&syncing.importer, creation).await?;
        syncing.finder.find_and_refresh_members().await?;
        Ok((topic_id, syncing, operations))
    }

    pub(crate) async fn open(
        p2panda: &Arc<p2panda::Node>,
        topic_id: TopicId,
        signed_logs: SqliteStore,
    ) -> Result<(Self, SpaceSubscription<Envelope>), ToolNodeError> {
        // A public group opens as a space nobody ever creates: of p2panda's
        // streams, it is the one that gives both an operation in the clear and
        // the changes of who is in a group.
        let (pending, operations) = p2panda
            .space_from::<Envelope>(*topic_id.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::group)?;
        let importer = pending.publisher().clone();
        let membership = Arc::new(Membership::default());
        let joining = membership.clone();
        let joining = spawn(async move {
            match pending.joined().await {
                Ok(space) => {
                    joining.set_group(Group::Private(Arc::new(space)));
                    joining.refresh_members().await;
                }
                Err(error) => {
                    log::warn!("Could not join a private group: {error}");
                    joining.give_up_joining();
                }
            }
        });
        let syncing = Self::new(
            p2panda,
            topic_id,
            signed_logs,
            importer,
            membership,
            Some(joining),
        );
        syncing.finder.find_and_refresh_members().await?;
        Ok((syncing, operations))
    }

    fn new(
        p2panda: &Arc<p2panda::Node>,
        topic_id: TopicId,
        signed_logs: SqliteStore,
        importer: StreamPublisher<Envelope>,
        membership: Arc<Membership>,
        joining: Option<Task>,
    ) -> Self {
        SyncingGroup {
            finder: PublicGroupFinder {
                p2panda: p2panda.clone(),
                signed_logs: signed_logs.clone(),
                topic_id,
                importer: importer.clone(),
                membership: membership.clone(),
            },
            membership,
            publishing: Mutex::default(),
            importer,
            signed_logs,
            _joining: joining,
        }
    }

    pub(crate) fn importer(&self) -> StreamPublisher<Envelope> {
        self.importer.clone()
    }

    pub(crate) async fn publish(
        &self,
        message: Envelope,
        me: &Author,
    ) -> Result<Published<'_>, ToolNodeError> {
        let publishing_lock = self.publishing.lock().await;
        let header = match self.membership.group()? {
            Group::Public(group) => {
                if !self.membership.may_write(me) {
                    return Err(ToolNodeError::MayNotWrite);
                }
                let message = Envelope {
                    seen_member_changes: group.newest_changes().await?,
                    ..message
                };
                publish_unencrypted(&self.importer, message).await?
            }
            Group::Private(space) => {
                let published = space.publish(message).await;
                let published = published.map_err(ToolNodeError::publish)?;
                let hash = published.hash();
                published.await.map_err(ToolNodeError::publish)?;
                // A space says only the hash of what it published, so the header
                // is read back.
                let operation: Option<Operation> = self
                    .signed_logs
                    .get_operation(&hash)
                    .await
                    .map_err(ToolNodeError::publish)?;
                operation.ok_or(ToolNodeError::NotKept)?.header
            }
        };
        Ok(Published {
            header,
            publishing_lock,
        })
    }

    /// As an app other than ours could.
    #[cfg(feature = "testing")]
    pub(crate) async fn publish_without_checking_membership(
        &self,
        message: Envelope,
    ) -> Result<(), ToolNodeError> {
        let Group::Public(group) = self.membership.group()? else {
            return Err(ToolNodeError::NotInTopicYet);
        };
        let message = Envelope {
            seen_member_changes: group.newest_changes().await?,
            ..message
        };
        publish_unencrypted(&self.importer, message).await?;
        Ok(())
    }

    pub(crate) fn ingest_arriving(
        &self,
        store: ToolStore,
        operations: SpaceSubscription<Envelope>,
    ) -> Task {
        let finder = self.finder.clone();
        let judge = GroupJudge { store, finder };
        ingest_judged_operations(Arc::new(judge), operations)
    }

    pub(crate) async fn close(&self) {
        let _ = self.importer.close().await;
    }
}

struct GroupJudge {
    store: ToolStore,
    finder: PublicGroupFinder,
}

impl Judge for GroupJudge {
    type Message = Envelope;
    type Accepted = ();

    fn topic_id(&self) -> TopicId {
        self.finder.topic_id
    }

    async fn verdict(&self, operation: &ProcessedOperation<Envelope>) -> Verdict<()> {
        let is_encrypted = match &operation.processed().header().extensions.variant {
            ExtensionsVariantV1::Basic(_) => false,
            ExtensionsVariantV1::Space(space) => {
                matches!(space.args, SpacesHeaderArgs::Application { .. })
            }
        };
        match self.finder.membership.group().ok() {
            // p2panda gives only what its members wrote.
            Some(Group::Private(_)) if is_encrypted => Verdict::Accept(()),
            Some(Group::Private(_)) => Verdict::Refuse("it is not encrypted"),
            Some(Group::Public(_)) if is_encrypted => {
                Verdict::Refuse("it is encrypted in a public group")
            }
            Some(Group::Public(group)) => {
                let seen = &operation.message().seen_member_changes;
                match group.could_write(operation.author(), seen).await {
                    Ok(CouldWrite::Yes) => Verdict::Accept(()),
                    Ok(CouldWrite::No) => {
                        Verdict::Refuse("its author was not let write in the group")
                    }
                    Ok(CouldWrite::NotKnownYet) => Verdict::Wait,
                    Err(error) => {
                        log::warn!("Could not tell who may write in a group: {error}");
                        Verdict::Wait
                    }
                }
            }
            // Only whoever is in a private group gets to decrypt, and is told so a
            // moment after the first operations.
            None if is_encrypted => Verdict::Accept(()),
            None => Verdict::Wait,
        }
    }

    fn ingest(&self, operation: &ProcessedOperation<Envelope>, (): ()) -> Result<(), StoreError> {
        ingest_envelope(
            &self.store,
            &self.finder.topic_id,
            operation.message(),
            operation.processed().header(),
        )
    }

    async fn group_changed(&self) -> Result<(), ToolNodeError> {
        self.finder.find_and_refresh_members().await
    }

    fn private_members_changed(&self, members: HashMap<ActorId, AccessLevel>) {
        self.finder.membership.set_members_if_private(members);
    }
}
