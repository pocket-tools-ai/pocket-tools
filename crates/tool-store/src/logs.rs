//! Reading the tool's own topics: each author's valid operations there are
//! a log, and whoever listens is told when one grows.

use tokio::sync::broadcast;
use tool::{
    Author, LogId, Op, OpHash, TopicId,
    api::{Log, LoggedOp, NewOperations, TopicLog},
};

use crate::{
    StoreError,
    database::SharedDatabase,
    operations::queries::{self, StoredOp},
};

/// Past these, whoever listens too slowly misses some: it then reads every
/// log's length again.
const NEW_OPERATIONS_KEPT: usize = 1024;

/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct Logs {
    database: SharedDatabase,
    grown: broadcast::Sender<NewOperations>,
}

impl Logs {
    pub(crate) fn new(database: SharedDatabase) -> Self {
        Logs {
            database,
            grown: broadcast::channel(NEW_OPERATIONS_KEPT).0,
        }
    }

    /// Each log of the tool's own topics that gets new valid operations from
    /// now on, with its length then. What is there already is read with
    /// `all_logs_for_topic`.
    pub fn new_operations(&self) -> broadcast::Receiver<NewOperations> {
        self.grown.subscribe()
    }

    pub(crate) fn announce(&self, became_valid: Vec<StoredOp>) {
        // A log that got several is told once, with the length it has now.
        let mut grown: Vec<NewOperations> = Vec::new();
        for stored in became_valid {
            let now = length_with(&stored);
            match grown
                .iter_mut()
                .find(|log| log.topic_id == now.topic_id && log.log_id == now.log_id)
            {
                Some(log) => log.length = log.length.max(now.length),
                None => grown.push(now),
            }
        }
        for log in grown {
            // Nobody may be listening.
            let _ = self.grown.send(log);
        }
    }

    /// Everyone with a valid operation in the topic.
    pub(crate) fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors(&self.database.lock().connection, topic)?)
    }

    /// Everyone with a valid operation in any of the tool's own topics.
    pub(crate) fn authors_of_every_topic(&self) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors_of_every_topic(
            &self.database.lock().connection,
        )?)
    }

    /// Every author's whole log in the topic, as they are now.
    pub fn whole_logs(&self, topic: &TopicId) -> Result<Vec<Log>, StoreError> {
        let database = self.database.lock();
        let mut logs = Vec::new();
        for author in queries::authors(&database.connection, topic)? {
            let ops = queries::log_from(&database.connection, topic, &author, 0)?;
            logs.push(Log {
                author,
                ops: ops.into_iter().map(|(_, op)| op).collect(),
            });
        }
        Ok(logs)
    }

    /// Every log of the topic with its length. A valid log has no gaps:
    /// whatever builds on a refused operation is refused too, so an
    /// operation's position in its log is its sequence number.
    pub fn all_logs_for_topic(&self, topic: &TopicId) -> Result<Vec<TopicLog>, StoreError> {
        let lengths = queries::log_lengths(&self.database.lock().connection, topic)?;
        Ok(lengths
            .into_iter()
            .map(|(author, length)| TopicLog::of_author(author, length))
            .collect())
    }

    /// The log's operations at positions `start` up to, not including, `end`.
    pub fn get_log(
        &self,
        topic: &TopicId,
        log_id: &LogId,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        let ops = queries::log_range(
            &self.database.lock().connection,
            topic,
            &log_id.author(),
            start,
            end,
        )?;
        Ok(logged(ops))
    }

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    pub fn get_log_by_timestamp(
        &self,
        topic: &TopicId,
        log_id: &LogId,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        let ops = queries::log_between_timestamps(
            &self.database.lock().connection,
            topic,
            &log_id.author(),
            start,
            end,
        )?;
        Ok(logged(ops))
    }

    /// What the operation builds on: the topic's heads its author had seen.
    /// Nothing for one this device does not have.
    pub fn builds_on(&self, op: &OpHash) -> Result<Vec<OpHash>, StoreError> {
        let deps = queries::deps(&self.database.lock().connection, op)?;
        Ok(deps.into_iter().map(|(dep, _)| dep).collect())
    }
}

/// A valid log has no gaps, so the log of an operation that just became
/// valid ends with it.
fn length_with(became_valid: &StoredOp) -> NewOperations {
    let author = became_valid.op.author;
    NewOperations {
        topic_id: became_valid.topic,
        log_id: LogId::of_author(author),
        author,
        length: became_valid.seq + 1,
    }
}

fn logged(ops: Vec<(u64, Op)>) -> Vec<LoggedOp> {
    ops.into_iter()
        .map(|(seq, op)| LoggedOp::at(seq, op))
        .collect()
}
