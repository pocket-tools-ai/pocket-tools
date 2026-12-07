use bytes::Bytes;
use iroh::{Endpoint, EndpointAddr};
use iroh_blobs::{
    ALPN, Hash,
    api::Store,
    protocol::{ChunkRangesSeq, PushRequest},
};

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
        .execute_push(connection, PushRequest::new(hash, ChunkRangesSeq::root()))
        .complete()
        .await?;
    Ok(())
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
