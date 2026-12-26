use tool::{
    Author, LogId, Op, TopicId,
    api::{GrownLog, LoggedOp, TopicLog},
};

use crate::{
    StoreError,
    database::SharedDatabase,
    operations::queries::{self, StoredOp},
};

#[derive(Clone)]
pub struct Logs {
    database: SharedDatabase,
}

impl Logs {
    pub(crate) fn new(database: SharedDatabase) -> Self {
        Logs { database }
    }

    pub(crate) fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors(&self.database.lock().connection, topic)?)
    }

    pub(crate) fn authors_of_every_topic(&self) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors_of_every_topic(
            &self.database.lock().connection,
        )?)
    }

    /// A valid log has no gaps, as whatever follows a refused operation is
    /// refused too: an operation's position in it is its sequence number.
    pub fn all_logs_for_topic(&self, topic: &TopicId) -> Result<Vec<TopicLog>, StoreError> {
        let lengths = queries::log_lengths(&self.database.lock().connection, topic)?;
        Ok(lengths
            .into_iter()
            .map(|(author, length)| TopicLog::of_author(author, length))
            .collect())
    }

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
}

pub(crate) fn list_grown_logs(became_valid: Vec<StoredOp>) -> impl Iterator<Item = GrownLog> {
    let mut grown: Vec<GrownLog> = Vec::new();
    for stored in became_valid {
        let now = length_with(&stored);
        match grown
            .iter_mut()
            .find(|known| known.topic_id == now.topic_id && known.log.log_id == now.log.log_id)
        {
            Some(known) => known.log.length = known.log.length.max(now.log.length),
            None => grown.push(now),
        }
    }
    grown.into_iter()
}

fn length_with(became_valid: &StoredOp) -> GrownLog {
    GrownLog {
        topic_id: became_valid.topic,
        log: TopicLog::of_author(became_valid.op.written.author, became_valid.seq + 1),
    }
}

fn logged(ops: Vec<(u64, Op)>) -> Vec<LoggedOp> {
    ops.into_iter()
        .map(|(seq, op)| LoggedOp::at(seq, op))
        .collect()
}
