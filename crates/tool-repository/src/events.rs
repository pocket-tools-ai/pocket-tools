use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::{Arc, Mutex},
};

use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use iroh::EndpointId;
use iroh_blobs::{
    Hash,
    provider::events::{
        AbortReason, ConnectMode, EventMask, EventSender, ObserveMode, ProviderMessage,
        RequestMode, RequestUpdate, ThrottleMode,
    },
};
use irpc::channel::mpsc;

use crate::{ToolRepository, database::EventKind};

/// How often one peer may fetch or push tools over iroh.
#[derive(Clone, Copy, Debug)]
pub struct PeerLimits {
    pub fetches: Quota,
    pub pushes: Quota,
}

impl Default for PeerLimits {
    fn default() -> Self {
        PeerLimits {
            fetches: Quota::per_second(nonzero(10)).allow_burst(nonzero(60)),
            pushes: Quota::per_minute(nonzero(1)).allow_burst(nonzero(5)),
        }
    }
}

fn nonzero(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).expect("not zero")
}

const MAX_REMEMBERED_CONNECTIONS: usize = 4096;

struct Peers {
    by_connection: Mutex<HashMap<u64, EndpointId>>,
    fetches: DefaultKeyedRateLimiter<EndpointId>,
    pushes: DefaultKeyedRateLimiter<EndpointId>,
}

impl Peers {
    fn allowed(&self, limiter: &DefaultKeyedRateLimiter<EndpointId>, connection_id: u64) -> bool {
        let peer = self
            .by_connection
            .lock()
            .ok()
            .and_then(|peers| peers.get(&connection_id).copied());
        peer.is_some_and(|peer| limiter.check_key(&peer).is_ok())
    }
}

/// What the iroh-blobs provider tells the repository: only kept tools are
/// served, each completed fetch counts as a download, and a tool pushed by
/// another node is kept once it passes the checks.
pub fn provider_events(repository: Arc<ToolRepository>, limits: PeerLimits) -> EventSender {
    let mask = EventMask {
        connected: ConnectMode::Notify,
        get: RequestMode::InterceptLog,
        get_many: RequestMode::Disabled,
        push: RequestMode::InterceptLog,
        observe: ObserveMode::None,
        throttle: ThrottleMode::None,
    };
    let (sender, mut receiver) = EventSender::channel(64, mask);
    let peers = Arc::new(Peers {
        by_connection: Mutex::default(),
        fetches: RateLimiter::keyed(limits.fetches),
        pushes: RateLimiter::keyed(limits.pushes),
    });
    tokio::spawn(async move {
        while let Some(message) = receiver.recv().await {
            handle(&repository, &peers, message).await;
        }
    });
    sender
}

async fn handle(repository: &Arc<ToolRepository>, peers: &Arc<Peers>, message: ProviderMessage) {
    match message {
        // A connection's close can arrive before its requests, so peers are
        // forgotten in bulk rather than when their connection closes.
        ProviderMessage::ClientConnectedNotify(connected) => {
            if let (Some(peer), Ok(mut by_connection)) =
                (connected.endpoint_id, peers.by_connection.lock())
            {
                if by_connection.len() >= MAX_REMEMBERED_CONNECTIONS {
                    by_connection.clear();
                }
                by_connection.insert(connected.connection_id, peer);
            }
        }
        ProviderMessage::GetRequestReceived(request) => {
            let hash = request.request.hash;
            let kept = request.request.ranges.is_blob()
                && repository
                    .stored(&hash.to_hex())
                    .is_ok_and(|stored| stored.is_some());
            let verdict = if !kept {
                Err(AbortReason::Permission)
            } else if !peers.allowed(&peers.fetches, request.connection_id) {
                Err(AbortReason::RateLimited)
            } else {
                Ok(())
            };
            let allowed = verdict.is_ok();
            request.tx.send(verdict).await.ok();
            if allowed {
                count_download(repository.clone(), hash, request.rx);
            }
        }
        ProviderMessage::PushRequestReceived(request) => {
            let hash = request.request.hash;
            let verdict = if !request.request.ranges.is_blob() {
                Err(AbortReason::Permission)
            } else if !peers.allowed(&peers.pushes, request.connection_id) {
                Err(AbortReason::RateLimited)
            } else {
                Ok(())
            };
            let allowed = verdict.is_ok();
            request.tx.send(verdict).await.ok();
            if allowed {
                adopt_when_received(repository.clone(), hash, request.rx);
            }
        }
        _ => {}
    }
}

fn count_download(
    repository: Arc<ToolRepository>,
    hash: Hash,
    mut updates: mpsc::Receiver<RequestUpdate>,
) {
    tokio::spawn(async move {
        while let Ok(Some(update)) = updates.recv().await {
            if let RequestUpdate::Completed(_) = update {
                if let Err(error) = repository.record(&hash.to_hex(), EventKind::Download) {
                    tracing::warn!(%hash, "could not count a download: {error}");
                }
                return;
            }
        }
    });
}

fn adopt_when_received(
    repository: Arc<ToolRepository>,
    hash: Hash,
    mut updates: mpsc::Receiver<RequestUpdate>,
) {
    tokio::spawn(async move {
        while let Ok(Some(update)) = updates.recv().await {
            match update {
                RequestUpdate::Completed(_) => {
                    match repository.adopt_pushed(hash).await {
                        Ok(added) => tracing::info!(%hash, new = added.new, "kept a pushed tool"),
                        Err(error) => tracing::info!(%hash, "refused a pushed tool: {error}"),
                    }
                    return;
                }
                RequestUpdate::Aborted(_) => return,
                _ => {}
            }
        }
    });
}
