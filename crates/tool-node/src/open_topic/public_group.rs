//! A group that anyone in the tool's network reads and only its members write
//! in. p2panda keeps who is in it, and this says what each of them could write:
//! p2panda itself only does so for a private one.
//!
//! The topic's id is the hash of the operation that created the group, so nobody
//! can pass another group off as it: p2panda's own id is random, and anyone could
//! create a second group with the same one.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{Arc, Mutex},
};

use p2panda::{
    Hash,
    operation::{ExtensionsVariantV1, Operation, SpacesHeaderArgs},
    spaces::{AccessLevel, ActorId, GroupId},
    streams::StreamPublisher,
};
use p2panda_auth::{
    Access as GroupAccess,
    group::GroupCrdt,
    traits::Operation as _,
    validation::{can_add_member, can_remove_member},
};
use p2panda_spaces::{AuthGroupState, AuthMessage, StrongRemoveResolver, global_groups_id};
use p2panda_store::{SqliteStore, groups::GroupsStore, operations::OperationStore};
use tool::TopicId;

use crate::{Envelope, ToolNodeError};

type GroupsState = AuthGroupState<()>;
type Groups = GroupCrdt<ActorId, Hash, AuthMessage<()>, (), StrongRemoveResolver<()>>;
type MembersWithLevel = Vec<(ActorId, AccessLevel)>;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MayHaveWritten {
    Yes,
    No,
    /// What the author had seen of the group has not arrived.
    NotKnownYet,
}

pub(crate) struct PublicGroup {
    p2panda: Arc<p2panda::Node>,
    signed_logs: SqliteStore,
    creation: Hash,
    group_id: GroupId,
    importer: StreamPublisher<Envelope>,
    /// Worked out again from the start otherwise. What they were at a point of
    /// the past never changes.
    members_by_seen_changes: Mutex<HashMap<BTreeSet<Hash>, Arc<MembersWithLevel>>>,
}

/// Signed, and not in any topic yet: its hash will be the topic's id.
pub(crate) async fn sign_group_creation(
    p2panda: &p2panda::Node,
) -> Result<Operation, ToolNodeError> {
    let only_me = [(p2panda.id(), GroupAccess::manage())];
    let (_, created) = p2panda
        .spaces_manager()
        .create_group(&only_me)
        .await
        .map_err(ToolNodeError::group)?;
    Ok(created.message.into_operation())
}

pub(crate) async fn import_one(
    importer: &StreamPublisher<Envelope>,
    operation: Operation,
) -> Result<(), ToolNodeError> {
    let imported = importer
        .import(futures::stream::iter([operation]))
        .await
        .map_err(ToolNodeError::group)?;
    imported.await.map_err(ToolNodeError::group)
}

impl PublicGroup {
    /// None while the operation that created it is not here, which is for ever
    /// if the topic is a private group.
    pub(crate) async fn find(
        p2panda: &Arc<p2panda::Node>,
        signed_logs: &SqliteStore,
        topic_id: TopicId,
        importer: &StreamPublisher<Envelope>,
    ) -> Result<Option<Self>, ToolNodeError> {
        let creation = Hash::from(*topic_id.as_bytes());
        let operation: Option<Operation> = signed_logs
            .get_operation(&creation)
            .await
            .map_err(ToolNodeError::database)?;
        let Some(group_id) = operation.as_ref().and_then(group_created_by) else {
            return Ok(None);
        };
        Ok(Some(PublicGroup {
            p2panda: p2panda.clone(),
            signed_logs: signed_logs.clone(),
            creation,
            group_id,
            importer: importer.clone(),
            members_by_seen_changes: Mutex::default(),
        }))
    }

    async fn state(&self) -> Result<GroupsState, ToolNodeError> {
        let state = self.signed_logs.get_groups_state(global_groups_id()).await;
        Ok(state.map_err(ToolNodeError::database)?.unwrap_or_default())
    }

    pub(crate) async fn members(&self) -> Result<MembersWithLevel, ToolNodeError> {
        let state = self.state().await?;
        members_after(&state, self.group_id, self.own_changes(&state))
    }

    /// Those that nothing else in the group came after.
    pub(crate) async fn newest_changes(&self) -> Result<Vec<Hash>, ToolNodeError> {
        let state = self.state().await?;
        let changes = self.own_changes(&state);
        let followed: HashSet<Hash> = changes
            .iter()
            .flat_map(|change| state.inner.operations[change].dependencies())
            .collect();
        let mut newest: Vec<Hash> = changes.difference(&followed).copied().collect();
        newest.sort();
        Ok(newest)
    }

    /// Goes only by what the author had seen, so every device says the same
    /// whatever arrives first.
    // TODO: someone removed can still write as if they had not seen it, with an
    // app other than ours. Saying in the removal which was their last operation
    // would close it.
    pub(crate) async fn may_have_written(
        &self,
        author: ActorId,
        seen_changes: &[Hash],
    ) -> Result<MayHaveWritten, ToolNodeError> {
        let seen: BTreeSet<Hash> = seen_changes.iter().copied().collect();
        if seen.is_empty() {
            return Ok(MayHaveWritten::No);
        }
        let known = self.remembered(&seen);
        let members = match known {
            Some(members) => members,
            None => {
                let state = self.state().await?;
                if seen
                    .iter()
                    .any(|change| !state.inner.operations.contains_key(change))
                {
                    return Ok(MayHaveWritten::NotKnownYet);
                }
                if !seen
                    .iter()
                    .all(|seen| self.own_changes(&state).contains(seen))
                {
                    return Ok(MayHaveWritten::No);
                }
                let members = members_after(&state, self.group_id, seen.iter().copied().collect())?;
                let members = Arc::new(members);
                self.members_by_seen_changes
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .insert(seen, members.clone());
                members
            }
        };
        let could_write = members
            .iter()
            .any(|(member, level)| *member == author && *level >= AccessLevel::Write);
        Ok(if could_write {
            MayHaveWritten::Yes
        } else {
            MayHaveWritten::No
        })
    }

    fn remembered(&self, seen: &BTreeSet<Hash>) -> Option<Arc<MembersWithLevel>> {
        self.members_by_seen_changes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(seen)
            .cloned()
    }

    /// All that came from the operation that created it, leaving out what somebody
    /// built on another creation with the same id.
    fn own_changes(&self, state: &GroupsState) -> HashSet<Hash> {
        let mut own = HashSet::new();
        if state.inner.operations.contains_key(&self.creation) {
            own.insert(self.creation);
        }
        loop {
            let found: Vec<Hash> = state
                .inner
                .operations
                .iter()
                .filter(|(hash, change)| {
                    let comes_from = change.dependencies();
                    change.group_id() == self.group_id
                        && !change.action().is_create()
                        && !own.contains(*hash)
                        && !comes_from.is_empty()
                        && comes_from.iter().all(|before| own.contains(before))
                })
                .map(|(hash, _)| *hash)
                .collect();
            if found.is_empty() {
                return own;
            }
            own.extend(found);
        }
    }

    pub(crate) async fn add(
        &self,
        member: ActorId,
        level: AccessLevel,
    ) -> Result<(), ToolNodeError> {
        can_add_member(self.p2panda.id(), member, &self.members().await?)
            .map_err(ToolNodeError::group)?;
        let access = GroupAccess {
            conditions: None,
            level,
        };
        let group = self.p2panda.spaces_manager().group(self.group_id);
        let group = group.created().await.map_err(ToolNodeError::group)?;
        let added = group.add(member, access).await;
        let added = added.map_err(ToolNodeError::group)?;
        import_one(&self.importer, added.message.into_operation()).await
    }

    pub(crate) async fn remove(&self, member: ActorId) -> Result<(), ToolNodeError> {
        can_remove_member(self.p2panda.id(), member, &self.members().await?)
            .map_err(ToolNodeError::group)?;
        let group = self.p2panda.spaces_manager().group(self.group_id);
        let group = group.created().await.map_err(ToolNodeError::group)?;
        let removed = group.remove(member).await.map_err(ToolNodeError::group)?;
        import_one(&self.importer, removed.message.into_operation()).await
    }
}

fn group_created_by(operation: &Operation) -> Option<GroupId> {
    let ExtensionsVariantV1::Space(space) = &operation.header.extensions.variant else {
        return None;
    };
    match &space.args {
        SpacesHeaderArgs::Group {
            group_id,
            group_action,
            ..
        } if group_action.is_create() => Some(*group_id),
        _ => None,
    }
}

fn members_after(
    state: &GroupsState,
    group_id: GroupId,
    changes: HashSet<Hash>,
) -> Result<MembersWithLevel, ToolNodeError> {
    let members = Groups::members_at(state, changes, group_id)
        .map_err(|error| ToolNodeError::group(error.to_string()))?;
    Ok(members
        .into_iter()
        .map(|(member, access)| (member, access.level))
        .collect())
}
