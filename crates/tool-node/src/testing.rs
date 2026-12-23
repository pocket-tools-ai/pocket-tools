//! For tests of devices: a relay in memory, and what they read and wait on.

use std::{path::Path, time::Duration};

use tool::{Op, TopicId};
pub use tool_relay::testing::MemRelay;

use crate::{Blobs, ToolNode};

/// A device's blobs that lets go at once of what nothing keeps, as others do
/// in time.
pub async fn forgetful_blobs(dir: &Path) -> Blobs {
    Blobs::freeing_every(dir, Duration::from_millis(200))
        .await
        .unwrap()
}

/// Every operation of the topic the node has now, each log in order.
pub fn ops_in(node: &ToolNode, topic: TopicId) -> Vec<Op> {
    let logs = &node.store.logs;
    let mut ops = Vec::new();
    for log in logs.all_logs_for_topic(&topic).unwrap() {
        let logged = logs.get_log(&topic, &log.log_id, 0, log.length).unwrap();
        ops.extend(logged.into_iter().map(|logged| logged.op));
    }
    ops
}

pub async fn until<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            if let Some(done) = check().await {
                return done;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting until {what}"))
}
