use std::{sync::Arc, time::Duration};

use p2panda::spaces::{AccessLevel, ActorId, Space};
use tokio::sync::watch;
use tool::{
    Author,
    api::{Access, Member},
};

use super::public_group::PublicGroup;
use crate::{Envelope, ToolNodeError, p2panda_ids::author};

const JOIN_WAIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub(crate) enum KnownGroup {
    /// This device is in it.
    Private(Arc<Space<Envelope>>),
    Public(Arc<PublicGroup>),
}

#[derive(Default)]
enum Opening {
    #[default]
    Waiting,
    Known(KnownGroup),
    /// p2panda waits again only once the topic is opened again.
    GaveUp,
}

#[derive(Default)]
pub(crate) struct Membership {
    opening: watch::Sender<Opening>,
    members: watch::Sender<Vec<Member>>,
}

impl Membership {
    pub(crate) fn known(&self) -> Result<KnownGroup, ToolNodeError> {
        match &*self.opening.borrow() {
            Opening::Known(group) => Ok(group.clone()),
            Opening::Waiting | Opening::GaveUp => Err(ToolNodeError::NotInTopicYet),
        }
    }

    /// For a public group, until what created it arrives; for a private one, until
    /// someone in it adds this device.
    pub(crate) async fn wait_until_known(&self) -> Result<KnownGroup, ToolNodeError> {
        let mut opening = self.opening.subscribe();
        let no_longer_waiting = opening.wait_for(|opening| !matches!(opening, Opening::Waiting));
        let _ = tokio::time::timeout(JOIN_WAIT, no_longer_waiting).await;
        self.known()
    }

    pub(super) async fn wait_for_space(&self) -> Result<Arc<Space<Envelope>>, ToolNodeError> {
        match self.wait_until_known().await? {
            KnownGroup::Private(space) => Ok(space),
            KnownGroup::Public(_) => Err(ToolNodeError::NotAnEncryptedBlob),
        }
    }

    /// That it is public is never taken back: its id says so. Someone could still
    /// make a space with the same one and add this device.
    pub(super) fn set_known(&self, group: KnownGroup) {
        self.opening.send_if_modified(|opening| {
            let is_public = matches!(opening, Opening::Known(KnownGroup::Public(_)));
            if !is_public {
                *opening = Opening::Known(group);
            }
            !is_public
        });
    }

    pub(super) fn is_known_public(&self) -> bool {
        matches!(
            *self.opening.borrow(),
            Opening::Known(KnownGroup::Public(_))
        )
    }

    pub(super) fn give_up_joining(&self) {
        self.opening.send_if_modified(|opening| {
            let was_waiting = matches!(opening, Opening::Waiting);
            if was_waiting {
                *opening = Opening::GaveUp;
            }
            was_waiting
        });
    }

    pub(super) fn gave_up_joining(&self) -> bool {
        matches!(*self.opening.borrow(), Opening::GaveUp)
    }

    pub(crate) fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.members.subscribe()
    }

    /// p2panda tells who is in a topic also to those who are not in it: they
    /// are shown nobody.
    pub(crate) fn set_members_if_private(
        &self,
        members: impl IntoIterator<Item = (ActorId, AccessLevel)>,
    ) {
        if let Ok(KnownGroup::Private(_)) = self.known() {
            self.set_members(members);
        }
    }

    fn set_members(&self, members: impl IntoIterator<Item = (ActorId, AccessLevel)>) {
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

    pub(crate) async fn refresh_members(&self) {
        let members = match self.known() {
            Ok(KnownGroup::Private(space)) => space.members().await.map_err(ToolNodeError::group),
            Ok(KnownGroup::Public(group)) => group.members().await,
            Err(_) => return,
        };
        match members {
            Ok(members) => self.set_members(members),
            Err(error) => log::warn!("Could not read who is in a group: {error}"),
        }
    }

    pub(crate) fn may_write(&self, author: &Author) -> bool {
        let members = self.members.borrow();
        members
            .iter()
            .any(|member| member.member == *author && member.access.may_write())
    }
}

/// None for whoever only holds the topic's operations without reading them:
/// no tool lets anyone in like that.
fn access(level: AccessLevel) -> Option<Access> {
    match level {
        AccessLevel::Pull => None,
        AccessLevel::Read => Some(Access::Read),
        AccessLevel::Write => Some(Access::Write),
        AccessLevel::Manage => Some(Access::Manage),
    }
}

pub(crate) fn access_level(access: Access) -> AccessLevel {
    match access {
        Access::Read => AccessLevel::Read,
        Access::Write => AccessLevel::Write,
        Access::Manage => AccessLevel::Manage,
    }
}
