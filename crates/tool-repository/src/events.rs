use std::{
    collections::{HashMap, VecDeque},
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
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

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
// A push is stored whole before it can be checked, so few at once bound the
// disk they can take before the garbage collector frees refused ones.
const MAX_PUSHES_AT_ONCE: usize = 8;

#[derive(Default)]
struct Connections {
    peers: HashMap<u64, EndpointId>,
    oldest_first: VecDeque<u64>,
}

impl Connections {
    fn remember(&mut self, connection_id: u64, peer: EndpointId) {
        if self.peers.insert(connection_id, peer).is_none() {
            self.oldest_first.push_back(connection_id);
        }
        while self.oldest_first.len() > MAX_REMEMBERED_CONNECTIONS {
            if let Some(oldest) = self.oldest_first.pop_front() {
                self.peers.remove(&oldest);
            }
        }
    }
}

// Keyed by peer; connections whose peer was forgotten share the None bucket
// rather than being refused.
struct Peers {
    connections: Mutex<Connections>,
    fetches: DefaultKeyedRateLimiter<Option<EndpointId>>,
    pushes: DefaultKeyedRateLimiter<Option<EndpointId>>,
    pushes_at_once: Arc<Semaphore>,
}

impl Peers {
    fn allowed(
        &self,
        limiter: &DefaultKeyedRateLimiter<Option<EndpointId>>,
        connection_id: u64,
    ) -> bool {
        let peer = self
            .connections
            .lock()
            .ok()
            .and_then(|connections| connections.peers.get(&connection_id).copied());
        limiter.check_key(&peer).is_ok()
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
        connections: Mutex::default(),
        fetches: RateLimiter::keyed(limits.fetches),
        pushes: RateLimiter::keyed(limits.pushes),
        pushes_at_once: Arc::new(Semaphore::new(MAX_PUSHES_AT_ONCE)),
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
        // forgotten oldest first rather than when their connection closes.
        ProviderMessage::ClientConnectedNotify(connected) => {
            if let (Some(peer), Ok(mut connections)) =
                (connected.endpoint_id, peers.connections.lock())
            {
                connections.remember(connected.connection_id, peer);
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
            let slot = peers.pushes_at_once.clone().try_acquire_owned().ok();
            let verdict = if !request.request.ranges.is_blob() {
                Err(AbortReason::Permission)
            } else if slot.is_none() || !peers.allowed(&peers.pushes, request.connection_id) {
                Err(AbortReason::RateLimited)
            } else {
                Ok(())
            };
            let allowed = verdict.is_ok();
            request.tx.send(verdict).await.ok();
            if let (true, Some(slot)) = (allowed, slot) {
                adopt_when_received(repository.clone(), hash, request.rx, slot);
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
    slot: OwnedSemaphorePermit,
) {
    tokio::spawn(async move {
        let _slot = slot;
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
