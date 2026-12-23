//! What a tool's node should hold of the device's blobs: worked out from the
//! tool's stores and the lists of bundles already on the device each time it is
//! asked, with nothing remembered in between.

use std::collections::BTreeMap;

use iroh_blobs::Hash;
use tool::{Author, TopicId};
use tool_store::{StoreError, ToolStore};

use super::{Blobs, iroh_hash};

/// Where an operation names a blob: whoever wrote in that topic may have
/// it, its author first.
pub(super) struct NamedIn {
    pub topic: TopicId,
    pub author: Author,
}

/// Every blob named by an operation of the tool's own topics that has not
/// been refused, and every blob of each bundle the versions want here: its
/// lists, and once those are on this device, the names in them and each file.
pub(super) async fn needed(
    store: &ToolStore,
    blobs: &Blobs,
    me: &Author,
) -> Result<BTreeMap<Hash, NamedIn>, StoreError> {
    let mut needed = BTreeMap::new();
    for named in store.blobs_named()? {
        needed.entry(iroh_hash(named.blob)).or_insert(NamedIn {
            topic: named.topic,
            author: named.author,
        });
    }
    let versions_topic = store.tool().versions_topic_id();
    for wanted in store.versions.bundles_wanted(me)? {
        for blob in blobs.bundle_blobs(wanted.bundle).await {
            needed.entry(blob).or_insert(NamedIn {
                topic: versions_topic,
                author: wanted.author,
            });
        }
    }
    Ok(needed)
}
