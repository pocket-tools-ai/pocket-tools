use std::collections::BTreeMap;

use iroh_blobs::Hash;
use tool::{Author, TopicId};
use tool_store::{StoreError, ToolStore};

use super::{Blobs, iroh_hash};

pub(super) struct NamedIn {
    pub topic: TopicId,
    pub author: Author,
}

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
    for wanted in store.versions.list_needed_bundles(me)? {
        for blob in blobs.bundle_blobs(wanted.bundle).await {
            needed.entry(blob).or_insert(NamedIn {
                topic: versions_topic,
                author: wanted.author,
            });
        }
    }
    Ok(needed)
}
