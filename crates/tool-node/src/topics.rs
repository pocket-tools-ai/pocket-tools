//! The tool's own topics in the open: the ones its rules name and do not
//! mark private, which the tool reads and writes through its calls.

use std::{ops::Deref, sync::Arc};

use p2panda::streams::{StreamEvent, StreamSubscription};
use serde_json::Value;
use tokio::task::AbortHandle;
use tokio_stream::StreamExt;
use tool::{Author, BlobHash, LogId, OpHash, TopicId};

use crate::{
    Blobs, Envelope, Log, LoggedOp, OperationsStore, StoreError, ToolNodeError, ToolStore, Topic,
    TopicLog,
    envelope::{draft, take_in},
    ephemeral::Ephemeral,
    open_topic::{OpenTopic, OpenTopics},
    p2panda_ids::op_hash,
    relay::NodeRelay,
};

/// The tool's own topics in the open that this device syncs, with what it
/// has of them.
pub(crate) struct ToolTopics {
    pub(crate) open_topics: OpenTopics<Envelope>,
    pub(crate) p2panda: Arc<p2panda::Node>,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) relay: NodeRelay,
    pub(crate) ephemeral: Ephemeral,
    pub(crate) me: Author,
}

impl ToolTopics {
    /// Starts syncing the topic, unless it is open already.
    pub(crate) async fn open(self: &Arc<Self>, topic: &Topic) -> Result<ToolTopic, ToolNodeError> {
        let opening = async {
            let (mut open, operations, ephemeral_messages) =
                OpenTopic::open(&self.p2panda, topic.id).await?;
            open.attach(self.receive(topic.id, operations));
            open.attach(
                self.ephemeral
                    .listen(topic.clone(), None, ephemeral_messages),
            );
            self.relay.nudge();
            Ok(open)
        };
        let open = self.open_topics.get_or_open(topic.id, opening).await?;
        Ok(self.handle(topic.id, open))
    }

    pub(crate) async fn get(self: &Arc<Self>, topic_id: &TopicId) -> Option<ToolTopic> {
        let open = self.open_topics.get(topic_id).await?;
        Some(self.handle(*topic_id, open))
    }

    fn handle(self: &Arc<Self>, id: TopicId, open: Arc<OpenTopic<Envelope>>) -> ToolTopic {
        ToolTopic {
            topics: self.clone(),
            open,
            logs: TopicLogs {
                id,
                operations: self.store.operations.clone(),
            },
        }
    }

    /// Takes in every operation p2panda delivers for the topic, then tells
    /// p2panda it has been dealt with, so it is not replayed at the next
    /// start. Until the task it gives is aborted.
    fn receive(
        &self,
        topic_id: TopicId,
        mut operations: StreamSubscription<Envelope>,
    ) -> AbortHandle {
        let store = self.store.clone();
        let receiving = tokio::spawn(async move {
            while let Some(event) = operations.next().await {
                let StreamEvent::Processed { operation, .. } = event else {
                    continue;
                };
                let header = operation.processed().header();
                // Left unacknowledged, so it comes again at the next start.
                if let Err(error) = take_in(&store, topic_id, header, operation.message()) {
                    let hash = header.hash();
                    eprintln!("Could not take in {hash} of {topic_id}: {error}");
                    continue;
                }
                if let Err(error) = operation.ack().await {
                    eprintln!("Could not acknowledge {}: {error}", header.hash());
                }
            }
        });
        receiving.abort_handle()
    }

    pub(crate) async fn close(&self) {
        for open in self.open_topics.take_all().await {
            open.close().await;
        }
    }
}

/// What this device has of one of the tool's own topics, private or not.
pub struct TopicLogs {
    pub(crate) id: TopicId,
    pub(crate) operations: OperationsStore,
}

impl TopicLogs {
    pub fn id(&self) -> TopicId {
        self.id
    }

    /// Every author's log in the topic, as they are now.
    pub fn logs(&self) -> Result<Vec<Log>, StoreError> {
        self.operations.logs(&self.id)
    }

    /// What an operation this device has builds on: the topic's heads its
    /// author had seen.
    pub fn builds_on(&self, op: &OpHash) -> Result<Vec<OpHash>, StoreError> {
        self.operations.builds_on(op)
    }

    /// Every log of the topic with its length.
    pub fn all_logs(&self) -> Result<Vec<TopicLog>, StoreError> {
        self.operations.all_logs_for_topic(&self.id)
    }

    /// The log's operations at positions `start` up to, not including, `end`.
    pub fn get_log(
        &self,
        log_id: &LogId,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        self.operations.get_log(&self.id, log_id, start, end)
    }

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    pub fn get_log_by_timestamp(
        &self,
        log_id: &LogId,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        self.operations
            .get_log_by_timestamp(&self.id, log_id, start, end)
    }
}

/// One of the tool's own topics in the open, while this device syncs it.
pub struct ToolTopic {
    topics: Arc<ToolTopics>,
    open: Arc<OpenTopic<Envelope>>,
    logs: TopicLogs,
}

impl Deref for ToolTopic {
    type Target = TopicLogs;

    fn deref(&self) -> &Self::Target {
        &self.logs
    }
}

impl ToolTopic {
    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here, so
    /// whoever reads right after sees it. Refused until the author's version
    /// with the rules of the bundle this device runs has arrived. Every blob
    /// it names must be on this device.
    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, ToolNodeError> {
        let topics = &self.topics;
        topics.blobs.has_all(&blobs).await?;
        let envelope = draft(&topics.store, &topics.me, &self.id, op_type, payload, blobs)?;
        let header = {
            let _one_at_a_time = self.open.publishing.lock().await;
            let header = self.open.publish(envelope.clone()).await?;
            take_in(&topics.store, self.id, &header, &envelope)?;
            header
        };
        topics.relay.nudge();
        Ok(op_hash(&header))
    }

    /// Sends a short-lived message to whoever has the tool open on the topic.
    pub async fn send_ephemeral(
        &self,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let ephemeral = &self.topics.ephemeral;
        let body = ephemeral.outgoing(&self.id, None, message_type, payload)?;
        self.open.send_ephemeral(body).await
    }
}
