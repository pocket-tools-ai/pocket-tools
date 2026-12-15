//! Reaching the others in a tool's network over the internet, not only on
//! the local network. Every device homes on the one iroh relay the app
//! gives, so whoever has written in the tool is reached there by their key
//! alone: no lookup service says where anyone is.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use p2panda::{RelayUrl, VerifyingKey};

pub(crate) struct Peers {
    p2panda: Arc<p2panda::Node>,
    relay: RelayUrl,
    me: VerifyingKey,
    met: Mutex<HashSet<VerifyingKey>>,
}

impl Peers {
    pub(crate) fn new(p2panda: Arc<p2panda::Node>, relay: RelayUrl, me: VerifyingKey) -> Self {
        Peers {
            p2panda,
            relay,
            me,
            met: Mutex::default(),
        }
    }

    /// From now on, also dials `author` through the relay.
    pub(crate) async fn meet(&self, author: VerifyingKey) {
        let new = author != self.me
            && self
                .met
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(author);
        if !new {
            return;
        }
        if let Err(error) = self
            .p2panda
            .insert_bootstrap(author, self.relay.clone())
            .await
        {
            log::warn!("Could not reach {author} through the relay: {error}");
        }
    }
}
