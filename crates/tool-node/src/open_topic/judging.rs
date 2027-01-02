//! What arrives in a topic with a group is judged by who was in it, as far as its
//! author had seen. What they had seen may come later: then it waits, and what comes
//! after it in its author's log waits with it.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use p2panda::{
    spaces::{AccessLevel, ActorId, SpaceSubscription},
    streams::{ProcessedOperation, StreamEvent},
};
use tokio_stream::StreamExt;
use tool::TopicId;
use tool_store::StoreError;

use super::{Payload, Task, spawn};
use crate::{ToolNodeError, ingest::was_written_in};

pub(crate) enum Verdict<Accepted> {
    Accept(Accepted),
    Refuse(&'static str),
    Wait,
}

pub(crate) trait Judge: Send + Sync + 'static {
    type Message: Payload;
    /// What was found out of an operation while judging it.
    type Accepted: Send;

    fn topic_id(&self) -> TopicId;

    fn verdict(
        &self,
        operation: &ProcessedOperation<Self::Message>,
    ) -> impl Future<Output = Verdict<Self::Accepted>> + Send;

    fn ingest(
        &self,
        operation: &ProcessedOperation<Self::Message>,
        accepted: Self::Accepted,
    ) -> Result<(), StoreError>;

    /// Whether what waits may be judged once this is ingested.
    fn says_which_group(&self, _message: &Self::Message) -> bool {
        false
    }

    fn group_changed(&self) -> impl Future<Output = Result<(), ToolNodeError>> + Send;

    fn private_members_changed(&self, _members: HashMap<ActorId, AccessLevel>) {}
}

pub(crate) fn ingest_judged_operations<J: Judge>(
    judge: Arc<J>,
    mut events: SpaceSubscription<J::Message>,
) -> Task {
    spawn(async move {
        let mut undecided = UndecidedOperations {
            judge,
            waiting: Vec::new(),
        };
        while let Some(event) = events.next().await {
            match event {
                StreamEvent::Processed { operation, .. } => undecided.decide(operation).await,
                StreamEvent::Group { .. } => undecided.group_changed().await,
                StreamEvent::Space { members, .. } => {
                    undecided.judge.private_members_changed(members);
                }
                _ => {}
            }
        }
    })
}

/// None is acknowledged while it waits, so it comes again at the next start.
struct UndecidedOperations<J: Judge> {
    judge: Arc<J>,
    waiting: Vec<ProcessedOperation<J::Message>>,
}

impl<J: Judge> UndecidedOperations<J> {
    async fn decide(&mut self, operation: ProcessedOperation<J::Message>) {
        let author = operation.author();
        // What it waits for may be this very one.
        let waiting = std::mem::take(&mut self.waiting);
        let (before, others) = waiting
            .into_iter()
            .partition(|waiting| waiting.author() == author);
        self.waiting = others;
        let mut in_order: Vec<_> = before;
        in_order.push(operation);
        self.decide_in_order(in_order).await;
    }

    async fn group_changed(&mut self) {
        if let Err(error) = self.judge.group_changed().await {
            log::warn!("Could not read who is in a group: {error}");
        }
        let waiting = std::mem::take(&mut self.waiting);
        self.decide_in_order(waiting).await;
    }

    async fn decide_in_order(&mut self, operations: Vec<ProcessedOperation<J::Message>>) {
        let topic_id = self.judge.topic_id();
        let mut authors_who_wait = HashSet::new();
        let mut learned_which_group = false;
        for operation in operations {
            let id = operation.id();
            let verdict = if !was_written_in(operation.processed().header(), &topic_id) {
                Verdict::Refuse("it was written in another topic")
            } else if authors_who_wait.contains(&operation.author()) {
                Verdict::Wait
            } else {
                self.judge.verdict(&operation).await
            };
            match verdict {
                Verdict::Accept(accepted) => {
                    if let Err(error) = self.judge.ingest(&operation, accepted) {
                        // Left unacknowledged, so it comes again at the next start.
                        log::warn!("Could not ingest {id} of {topic_id}: {error}");
                        continue;
                    }
                    learned_which_group |= self.judge.says_which_group(operation.message());
                }
                Verdict::Refuse(why) => log::warn!("Refused {id} in {topic_id}: {why}"),
                Verdict::Wait => {
                    authors_who_wait.insert(operation.author());
                    self.waiting.push(operation);
                    continue;
                }
            }
            if let Err(error) = operation.ack().await {
                log::warn!("Could not acknowledge {id}: {error}");
            }
        }
        if learned_which_group {
            Box::pin(self.group_changed()).await;
        }
    }
}
