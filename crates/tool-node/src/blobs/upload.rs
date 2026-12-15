use p2panda::{operation::LogId, spaces::application_log_id};
use p2panda_core::SeqNum;
use tool::{BundleHash, TopicId};

use super::{Blobs, iroh_hash};
use crate::{
    ToolStore,
    relay::{AuthorLog, BlobRelay, upload_blob},
};

/// Hands the relay the blobs the log's operations from `from` on name,
/// those this device has. A version names its bundle, and with it every
/// blob the bundle is made of.
pub(crate) async fn upload_named_in_log(
    store: &ToolStore,
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    topic: p2panda::Topic,
    log: AuthorLog,
    from: SeqNum,
) -> Result<(), anyhow::Error> {
    // A space's control messages are in logs of their own, which name no
    // blobs.
    let is_application_log = LogId::from_topic(topic) == log.log_id
        || application_log_id((*topic.as_bytes()).into()) == log.log_id;
    if !is_application_log {
        return Ok(());
    }
    let topic_id = TopicId::from(*topic.as_bytes());
    let names_bundles = topic_id == store.versions_topic_id();
    let named = store.blobs_in_log(&topic_id, &log.author.to_hex(), u64::from(from))?;
    for blob in named {
        let hashes = if names_bundles {
            blobs.bundle_blobs(BundleHash::from(*blob.as_bytes())).await
        } else {
            vec![iroh_hash(blob)]
        };
        for hash in hashes {
            if blobs.has(hash).await {
                upload_blob(blobs, relay, hash).await?;
            }
        }
    }
    Ok(())
}
