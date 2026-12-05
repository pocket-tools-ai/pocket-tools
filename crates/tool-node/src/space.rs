use p2panda::spaces::{AccessLevel, ActorId, Space};
use serde::Serialize;
use tokio::sync::{Mutex, watch};

use crate::processors::Envelope;

/// Someone in a private topic, and what they may do there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SpaceMember {
    pub member: String,
    pub access: String,
}

/// A private topic as this device follows it: p2panda's space once this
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
