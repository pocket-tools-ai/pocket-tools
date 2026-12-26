//! For tests of devices: a relay in memory, and what they read and wait on.

use std::{path::Path, sync::Arc, time::Duration};

use tool::{Op, Tool, TopicId};
pub use tool_relay::testing::MemRelay;

use crate::{Blobs, Credentials, Relays, ToolNode, ToolNodeConfig};

pub async fn open_blobs_with_fast_gc(dir: &Path) -> Blobs {
    Blobs::open_with_gc_interval(dir, Duration::from_millis(200))
        .await
        .unwrap()
}

/// The node of a tool this device has installed: `blobs` has its bundle.
pub async fn open_node_of_installed_tool(
    tool: Arc<Tool>,
    credentials: &Credentials,
    blobs: Blobs,
    relays: Option<Relays>,
    dir: &Path,
) -> ToolNode {
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs
        .keep_running_bundle(tool.network_id(), bundle)
        .await
        .unwrap();
    ToolNode::open(ToolNodeConfig {
        tool,
        credentials: credentials.clone(),
        blobs,
        relays,
        iroh_relay: None,
        dir: dir.to_path_buf(),
    })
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
