//! Every device homes on the one iroh relay the app gives, so an author's key is
//! enough to reach them there: no lookup service is needed.

use std::{collections::HashSet, sync::Arc};

use p2panda::{RelayUrl, VerifyingKey};
use tokio::sync::broadcast::error::RecvError;
use tool::Author;
use tool_store::{StoreEvent, ToolStore};

use crate::{
    open_topic::{Task, spawn},
    p2panda_ids::verifying_key,
};

pub(crate) fn dial_authors(
    p2panda: Arc<p2panda::Node>,
    relay: RelayUrl,
    me: Author,
    store: ToolStore,
) -> Task {
    spawn(async move {
        // Listening before reading, so nobody is missed in between.
        let mut events = store.events();
        let mut dialed = Dialed::default();
        let dial = async |author: VerifyingKey| {
            if let Err(error) = p2panda.insert_bootstrap(author, relay.clone()).await {
                log::warn!("Could not reach {author} through the relay: {error}");
            }
        };
        for author in dialed.mark_every_author_dialed_and_give_new(&store, &me) {
            dial(author).await;
        }
        loop {
            let authors = match events.recv().await {
                Ok(StoreEvent::LogGrew(new)) => {
                    dialed.mark_dialed_and_give_new(&[new.log.author], &me)
                }
                Ok(StoreEvent::ChangeRequested(request)) => {
                    dialed.mark_dialed_and_give_new(&[request.author], &me)
                }
                // Whoever did these wrote in the tool before, or will again, and nobody is dialed for an operation that is not
                // valid yet.
                Ok(
                    StoreEvent::VersionPublished(_)
                    | StoreEvent::AuthorsChanged
                    | StoreEvent::ChangeRequestDeclined { .. }
                    | StoreEvent::ChangeRequestWithdrawn { .. }
                    | StoreEvent::OperationIngested,
                ) => continue,
                Err(RecvError::Lagged(_)) => {
                    dialed.mark_every_author_dialed_and_give_new(&store, &me)
                }
                Err(RecvError::Closed) => break,
            };
            for author in authors {
                dial(author).await;
            }
        }
    })
}

#[derive(Default)]
struct Dialed(HashSet<Author>);

impl Dialed {
    fn mark_dialed_and_give_new(&mut self, authors: &[Author], me: &Author) -> Vec<VerifyingKey> {
        authors
            .iter()
            .filter(|author| *author != me && self.0.insert(**author))
            .filter_map(verifying_key)
            .collect()
    }

    fn mark_every_author_dialed_and_give_new(
        &mut self,
        store: &ToolStore,
        me: &Author,
    ) -> Vec<VerifyingKey> {
        match store.every_author() {
            Ok(authors) => self.mark_dialed_and_give_new(&authors, me),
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
    use crate::p2panda_ids::author;

    fn someone() -> Author {
        author(&p2panda::Credentials::generate().verifying_key())
    }

    fn not_a_key() -> Author {
        (0..=u8::MAX)
            .map(|byte| Author::from([byte; 32]))
            .find(|author| verifying_key(author).is_none())
            .expect("some bytes are no key")
    }

    #[test]
    fn an_author_is_dialed_once_and_this_device_never() {
        let (me, marta, joan) = (someone(), someone(), someone());
        let mut dialed = Dialed::default();

        let first = dialed.mark_dialed_and_give_new(&[me, marta, marta], &me);
        assert_eq!(first, vec![verifying_key(&marta).unwrap()]);

        let later = dialed.mark_dialed_and_give_new(&[marta, not_a_key(), joan, me], &me);
        assert_eq!(later, vec![verifying_key(&joan).unwrap()]);
    }
}
