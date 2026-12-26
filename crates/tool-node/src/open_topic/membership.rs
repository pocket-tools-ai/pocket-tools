use std::{sync::Arc, time::Duration};

use p2panda::spaces::{AccessLevel, ActorId, Space};
use tokio::sync::watch;
use tool::{
    Author,
    api::{Access, Member},
};

use crate::{Envelope, ToolNodeError, p2panda_ids::author};

/// How long this device may take to be in the topic again after the node
/// opens.
const JOIN_WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
enum Joining {
    #[default]
    Waiting,
    Joined(Arc<Space<Envelope>>),
    /// p2panda waits again only once the topic is opened again.
    GaveUp,
}

/// Whether this device is in a private topic, and who else is.
#[derive(Default)]
pub(crate) struct Membership {
    joining: watch::Sender<Joining>,
    members: watch::Sender<Vec<Member>>,
}

impl Membership {
    pub(crate) fn joined_space(&self) -> Result<Arc<Space<Envelope>>, ToolNodeError> {
        match &*self.joining.borrow() {
            Joining::Joined(space) => Ok(space.clone()),
            Joining::Waiting | Joining::GaveUp => Err(ToolNodeError::NotInTopicYet),
        }
    }

    /// Also a topic this device was in before takes a moment each time the
    /// node opens.
    pub(crate) async fn wait_until_joined(&self) -> Result<Arc<Space<Envelope>>, ToolNodeError> {
        let mut joining = self.joining.subscribe();
        let no_longer_waiting = joining.wait_for(|joining| !matches!(joining, Joining::Waiting));
        let _ = tokio::time::timeout(JOIN_WAIT, no_longer_waiting).await;
        self.joined_space()
    }

    pub(super) async fn set_joined(&self, space: Space<Envelope>) {
        self.joining.send_replace(Joining::Joined(Arc::new(space)));
        self.refresh_members().await;
    }

    pub(super) fn give_up_joining(&self) {
        self.joining.send_replace(Joining::GaveUp);
    }

    pub(super) fn gave_up_joining(&self) -> bool {
        matches!(*self.joining.borrow(), Joining::GaveUp)
    }

    /// Empty until this device is in the topic.
    pub(crate) fn members(&self) -> watch::Receiver<Vec<Member>> {
        self.members.subscribe()
    }

    /// p2panda tells who is in a topic also to those who are not in it: they
    /// are shown nobody.
    pub(crate) fn set_members_if_joined(
        &self,
        members: impl IntoIterator<Item = (ActorId, AccessLevel)>,
    ) {
        if self.joined_space().is_ok() {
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
        if let Ok(space) = self.joined_space()
            && let Ok(members) = space.members().await
        {
            self.set_members(members);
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
