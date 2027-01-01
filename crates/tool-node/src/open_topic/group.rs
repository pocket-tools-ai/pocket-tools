//! A topic with members. It is opened without knowing whether it is private:
//! what arrives says so. A public one begins with the operation its id is the
//! hash of. A private one is what p2panda calls a space, and lets this device in.

use std::{collections::HashSet, sync::Arc};

use p2panda::{
    Hash,
    operation::{ExtensionsVariantV1, Operation, SpacesHeaderArgs},
    spaces::SpaceSubscription,
    streams::{ProcessedOperation, StreamEvent, StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use tokio::sync::Mutex;
use tokio_stream::StreamExt;
use tool::{Author, TopicId};
use tool_store::ToolStore;

use super::{
    Membership, Published, Task,
    membership::KnownGroup,
    open::publish_unencrypted,
    public_group::{MayHaveWritten, PublicGroup, import_one, sign_group_creation},
    spawn,
};
use crate::{
    Envelope, ToolNodeError,
    envelope::ingest_envelope,
    ingest::{ingest_and_acknowledge, was_written_in},
};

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
    async fn look(&self) -> Result<(), ToolNodeError> {
        if !self.membership.is_known_public() {
            let found = PublicGroup::find(
                &self.p2panda,
                &self.signed_logs,
                self.topic_id,
                &self.importer,
            );
            let Some(group) = found.await? else {
                return Ok(());
            };
            self.membership
                .set_known(KnownGroup::Public(Arc::new(group)));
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
        let (created, operations) = p2panda
            .create_space_with_id::<Envelope>(*topic_id.as_bytes())
            .await
            .map_err(ToolNodeError::group)?;
        let importer = created.publisher().clone();
        let membership = Arc::new(Membership::default());
        membership.set_known(KnownGroup::Private(Arc::new(created)));
        membership.refresh_members().await;
        let syncing = Self::with(p2panda, topic_id, signed_logs, importer, membership, None);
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
        syncing.finder.look().await?;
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
                    joining.set_known(KnownGroup::Private(Arc::new(space)));
                    joining.refresh_members().await;
                }
                Err(error) => {
                    log::warn!("Could not join a private group: {error}");
                    joining.give_up_joining();
                }
            }
        });
        let syncing = Self::with(
            p2panda,
            topic_id,
            signed_logs,
            importer,
            membership,
            Some(joining),
        );
        syncing.finder.look().await?;
        Ok((syncing, operations))
    }

    fn with(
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
        let header = match self.membership.known()? {
            KnownGroup::Public(group) => {
                if !self.membership.may_write(me) {
                    return Err(ToolNodeError::MayNotWrite);
                }
                let message = Envelope {
                    seen_member_changes: group.newest_changes().await?,
                    ..message
                };
                publish_unencrypted(&self.importer, message).await?
            }
            KnownGroup::Private(space) => {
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
        let KnownGroup::Public(group) = self.membership.known()? else {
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
        mut events: SpaceSubscription<Envelope>,
    ) -> Task {
        let finder = self.finder.clone();
        spawn(async move {
            let mut undecided = UndecidedOperations {
                store,
                finder,
                waiting: Vec::new(),
            };
            while let Some(event) = events.next().await {
                match event {
                    StreamEvent::Processed { operation, .. } => undecided.decide(operation).await,
                    StreamEvent::Group { .. } => undecided.group_changed().await,
                    StreamEvent::Space { members, .. } => {
                        undecided.finder.membership.set_members_if_private(members);
                    }
                    _ => {}
                }
            }
        })
    }

    pub(crate) async fn close(&self) {
        let _ = self.importer.close().await;
    }
}

enum Verdict {
    Accept,
    Refuse(&'static str),
    Wait,
}

/// None is acknowledged while it waits, so it comes again at the next start.
struct UndecidedOperations {
    store: ToolStore,
    finder: PublicGroupFinder,
    waiting: Vec<ProcessedOperation<Envelope>>,
}

impl UndecidedOperations {
    async fn decide(&mut self, operation: ProcessedOperation<Envelope>) {
        let author = operation.author();
        if self.waiting.iter().any(|before| before.author() == author) {
            self.waiting.push(operation);
            return;
        }
        self.decide_in_order(vec![operation]).await;
    }

    async fn group_changed(&mut self) {
        if let Err(error) = self.finder.look().await {
            log::warn!("Could not read who is in a group: {error}");
        }
        let waiting = std::mem::take(&mut self.waiting);
        self.decide_in_order(waiting).await;
    }

    async fn decide_in_order(&mut self, operations: Vec<ProcessedOperation<Envelope>>) {
        let mut authors_who_wait = HashSet::new();
        for operation in operations {
            let verdict = if authors_who_wait.contains(&operation.author()) {
                Verdict::Wait
            } else {
                self.verdict(&operation).await
            };
            match verdict {
                Verdict::Accept => {
                    ingest_and_acknowledge(
                        &self.store,
                        &self.finder.topic_id,
                        &operation,
                        ingest_envelope,
                    )
                    .await;
                }
                Verdict::Refuse(why) => {
                    log::warn!(
                        "Refused {} in {}: {why}",
                        operation.id(),
                        self.finder.topic_id
                    );
                    if let Err(error) = operation.ack().await {
                        log::warn!("Could not acknowledge {}: {error}", operation.id());
                    }
                }
                Verdict::Wait => {
                    authors_who_wait.insert(operation.author());
                    self.waiting.push(operation);
                }
            }
        }
    }

    async fn verdict(&self, operation: &ProcessedOperation<Envelope>) -> Verdict {
        let header = operation.processed().header();
        if !was_written_in(header, &self.finder.topic_id) {
            return Verdict::Refuse("it was written in another topic");
        }
        let known = self.finder.membership.known().ok();
        let is_encrypted = match &header.extensions.variant {
            ExtensionsVariantV1::Basic(_) => false,
            ExtensionsVariantV1::Space(space) => {
                matches!(space.args, SpacesHeaderArgs::Application { .. })
            }
        };
        match known {
            // p2panda gives only what its members wrote.
            Some(KnownGroup::Private(_)) if is_encrypted => Verdict::Accept,
            Some(KnownGroup::Private(_)) => Verdict::Refuse("it is not encrypted"),
            Some(KnownGroup::Public(_)) if is_encrypted => {
                Verdict::Refuse("it is encrypted in a public group")
            }
            Some(KnownGroup::Public(group)) => {
                let seen: &[Hash] = &operation.message().seen_member_changes;
                match group.may_have_written(operation.author(), seen).await {
                    Ok(MayHaveWritten::Yes) => Verdict::Accept,
                    Ok(MayHaveWritten::No) => {
                        Verdict::Refuse("its author was not let write in the group")
                    }
                    Ok(MayHaveWritten::NotKnownYet) => Verdict::Wait,
                    Err(error) => {
                        log::warn!("Could not tell who may write in a group: {error}");
                        Verdict::Wait
                    }
                }
            }
            // Only whoever is in a private group gets to decrypt, and is told so a
            // moment after the first operations.
            None if is_encrypted => Verdict::Accept,
            None => Verdict::Wait,
        }
    }
}
