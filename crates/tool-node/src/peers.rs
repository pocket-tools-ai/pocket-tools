//! Reaching the others in a tool's network over the internet, not only on
//! the local network. Every device homes on the one iroh relay the app
//! gives, so whoever has written in the tool is reached there by their key
//! alone: no lookup service says where anyone is.

use std::{collections::HashSet, sync::Arc};

use p2panda::{RelayUrl, VerifyingKey};
use tokio::{sync::broadcast::error::RecvError, task::AbortHandle};

use crate::{ToolStore, VersionsEvent};

/// Dials, through the relay, everyone who has written in the tool: those
/// the store already has, then each new author as their operations arrive.
/// Until the task it gives is aborted.
pub(crate) fn dial_authors(
    p2panda: Arc<p2panda::Node>,
    relay: RelayUrl,
    me: VerifyingKey,
    store: ToolStore,
) -> AbortHandle {
    let dialing = tokio::spawn(async move {
        // Listening before reading, so nobody who arrives in between is missed.
        let mut new_operations = store.operations.new_operations();
        let mut versions_events = store.versions.events();
        let mut dialed = Dialed::default();
        let dial = async |author: VerifyingKey| {
            if let Err(error) = p2panda.insert_bootstrap(author, relay.clone()).await {
                log::warn!("Could not reach {author} through the relay: {error}");
            }
        };
        for author in dialed.not_yet(&store, &me.to_hex()) {
            dial(author).await;
        }
        loop {
            let heard = tokio::select! {
                new = new_operations.recv() => new.map(|new| Some(new.author)),
                event = versions_events.recv() => event.map(|event| match event {
                    VersionsEvent::ChangeRequested(request) => Some(request.author),
                    // Only the tool's author publishes these.
                    VersionsEvent::VersionPublished(_)
                    | VersionsEvent::ChangeRequestDeclined { .. } => None,
                }),
            };
            let authors = match heard {
                Ok(Some(author)) => dialed.first_time(&[author], &me.to_hex()),
                Ok(None) => continue,
                // Some went unheard: whoever wrote them is in the store.
                Err(RecvError::Lagged(_)) => dialed.not_yet(&store, &me.to_hex()),
                Err(RecvError::Closed) => break,
            };
            for author in authors {
                dial(author).await;
            }
        }
    });
    dialing.abort_handle()
}

/// Whoever p2panda was already told to dial in this run: it is told of each
/// author once, however many operations of theirs arrive.
#[derive(Default)]
struct Dialed(HashSet<String>);

impl Dialed {
    /// Those of `authors` still to dial, who from now on count as dialed.
    /// Never this device, and nobody whose name is not a key.
    fn first_time(&mut self, authors: &[String], me: &str) -> Vec<VerifyingKey> {
        authors
            .iter()
            .filter(|author| *author != me && self.0.insert((*author).clone()))
            .filter_map(|author| author.parse().ok())
            .collect()
    }

    /// Everyone who has written in the tool and is still to dial.
    fn not_yet(&mut self, store: &ToolStore, me: &str) -> Vec<VerifyingKey> {
        match store.every_author() {
            Ok(authors) => self.first_time(&authors, me),
            Err(error) => {
                log::warn!("Could not read who has written in the tool: {error}");
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn someone() -> String {
        p2panda::Credentials::generate().verifying_key().to_hex()
    }

    #[test]
    fn an_author_is_dialed_once_and_this_device_never() {
        let (me, marta, joan) = (someone(), someone(), someone());
        let mut dialed = Dialed::default();

        let first = dialed.first_time(&[me.clone(), marta.clone(), marta.clone()], &me);
        assert_eq!(first, vec![marta.parse().unwrap()]);

        let later = dialed.first_time(
            &[marta, "not a key".to_string(), joan.clone(), me.clone()],
            &me,
        );
        assert_eq!(later, vec![joan.parse().unwrap()]);
    }
}
