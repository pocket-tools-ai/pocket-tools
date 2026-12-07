use std::time::Duration;

use bytes::Bytes;
use iroh::{Endpoint, EndpointAddr};
use iroh_blobs::{
    ALPN, Hash,
    api::Store,
    protocol::{ChunkRangesSeq, ObserveRequest, PushRequest},
};
use n0_future::StreamExt;

const RECEIVED_TIMEOUT: Duration = Duration::from_secs(30);

/// Hands a tool from `store` to another node, which keeps it only if it
/// passes its own checks. Used to share a tool with an always-on node: the
/// receiver pulls nothing, so this works while the app is open.
pub async fn push(
    endpoint: &Endpoint,
    store: &Store,
    to: impl Into<EndpointAddr>,
    hash: Hash,
) -> anyhow::Result<()> {
    let connection = endpoint.connect(to, ALPN).await?;
    store
        .remote()
        .execute_push(
            connection.clone(),
            PushRequest::new(hash, ChunkRangesSeq::root()),
        )
        .complete()
        .await?;
    // Sending finishes before the other node has read it all, and closing the
    // connection then would lose the rest: wait until it has the whole tool.
    tokio::time::timeout(RECEIVED_TIMEOUT, received(store, connection, hash)).await??;
    Ok(())
}

async fn received(
    store: &Store,
    connection: iroh::endpoint::Connection,
    hash: Hash,
) -> anyhow::Result<()> {
    let mut observed = std::pin::pin!(
        store
            .remote()
            .observe(connection, ObserveRequest::new(hash))
    );
    while let Some(bitfield) = observed.next().await {
        if bitfield?.is_complete() {
            return Ok(());
        }
    }
    anyhow::bail!("the other node closed the connection before it had the whole tool")
}

/// Fetches a tool from another node into `store`. Check it before
/// installing or keeping it: no node trusts another's verdict.
pub async fn fetch(
    endpoint: &Endpoint,
    store: &Store,
    from: impl Into<EndpointAddr>,
    hash: Hash,
) -> anyhow::Result<Bytes> {
    let connection = endpoint.connect(from, ALPN).await?;
    store.remote().fetch(connection, hash).complete().await?;
    Ok(store.get_bytes(hash).await?)
}
