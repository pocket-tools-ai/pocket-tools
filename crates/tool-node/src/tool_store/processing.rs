use super::ToolStore;
use tool::VERSIONS_TOPIC_TYPE;

use crate::{
    Database, NodeError, Status, StoredOp,
    processors::{self, dependencies::Verdict},
    versions,
};

impl ToolStore {
    /// Pushes every unfinished operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it.
    pub(super) fn run_processors(&self, database: &Database) -> Result<(), NodeError> {
        loop {
            let mut any_became_final = false;
            for hash in database.unfinished()? {
                if self.process(database, &hash)? {
                    any_became_final = true;
                }
            }
            if !any_became_final {
                return Ok(());
            }
        }
    }

    /// Whether the operation became final: accepted or refused. False while
    /// it still waits for what it depends on.
    fn process(&self, database: &Database, hash: &str) -> Result<bool, NodeError> {
        let Some(received) = database.op(hash)? else {
            return Ok(false);
        };
        let Some(topic_type) = database.topic_type(&received.topic)? else {
            return Ok(false);
        };
        if topic_type == VERSIONS_TOPIC_TYPE {
            return self.process_version(database, &received);
        }
        // First of all, the rules it is judged under: the ones it names,
        // which the author may not have published yet as far as this device
        // knows.
        let in_order = versions::rules_in_order(database, &self.tool)?;
        match processors::rules::find(database, &self.tool, &in_order, &received)? {
            processors::rules::Verdict::Waiting => return Ok(false),
            processors::rules::Verdict::Rejected(_) => return Ok(true),
            processors::rules::Verdict::Found => {}
        }
        // One that passed the schema step already passed the ones before it.
        if received.status == Status::Received {
            match processors::dependencies::process(database, &received)? {
                Verdict::Waiting => return Ok(false),
                Verdict::Rejected(_) => return Ok(true),
                Verdict::Ready => {}
            }
            if processors::rules::check_dependencies(database, &in_order, &received)?.is_err() {
                return Ok(true);
            }
            if processors::schema::process(database, &self.tool, &topic_type, &received)?.is_err() {
                return Ok(true);
            }
        }
        // Accepted or refused, the verdict is in the database now.
        let _verdict =
            processors::validation::process(database, &self.tool, &topic_type, &received)?;
        Ok(true)
    }

    /// A version the author published: judged by the app's own rules, the
    /// same whatever the tool's. Like any operation, it waits for the one
    /// before it in its author's log, and is refused if that one was.
    fn process_version(&self, database: &Database, received: &StoredOp) -> Result<bool, NodeError> {
        match processors::dependencies::process(database, received)? {
            Verdict::Waiting => return Ok(false),
            Verdict::Rejected(_) => return Ok(true),
            Verdict::Ready => {}
        }
        let status = match versions::check(database, &self.tool, &received.op)? {
            Ok(()) => Status::Valid,
            Err(_) => Status::Rejected,
        };
        database.set_status(&received.op.hash, status)?;
        Ok(true)
    }
}
