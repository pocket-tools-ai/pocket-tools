use tool::{OpHash, api::NewOperations};

use crate::{ChangeRequest, Version};

/// Past these, whoever listens too slowly misses some: it then reads again
/// what it follows, which is all in the store.
pub(crate) const STORE_EVENTS_BUFFER: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreEvent {
    /// Valid yet or not: what becomes valid has an event of its own. For
    /// whoever acts on an operation before that, as what fetches the blobs
    /// it names does.
    OperationIngested,
    /// A log of one of the tool's own topics got new valid operations, and
    /// has this length now. A log that got several at once is told once.
    LogGrew(NewOperations),
    VersionPublished(Version),
    ChangeRequested(ChangeRequest),
    ChangeRequestDeclined {
        request: OpHash,
    },
}
