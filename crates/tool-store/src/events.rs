use tool::{OpHash, api::GrownLog};

use crate::{ChangeRequest, Version};

/// Whoever listens too slowly misses the oldest, and reads the store again.
pub(crate) const STORE_EVENTS_BUFFER: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreEvent {
    /// Valid yet or not.
    OperationIngested,
    LogGrew(GrownLog),
    VersionPublished(Version),
    ChangeRequested(ChangeRequest),
    /// Who they are, what they go by, or who asks to be one.
    AuthorsChanged,
    ChangeRequestDeclined {
        request: OpHash,
    },
    ChangeRequestWithdrawn {
        request: OpHash,
    },
}
