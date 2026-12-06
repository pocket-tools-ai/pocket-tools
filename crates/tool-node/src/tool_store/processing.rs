use super::ToolStore;
use crate::{
    Database, NodeError, Status,
    processors::{self, dependencies::Verdict},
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
        // One that passed the schema step already passed the ones before it.
        if received.status == Status::Received {
            match processors::dependencies::process(database, &received)? {
                Verdict::Waiting => return Ok(false),
                Verdict::Rejected(_) => return Ok(true),
                Verdict::Ready => {}
            }
            let schema_validator = self.schema_validator.as_ref();
            if processors::schema::process(
                database,
                &self.tool,
                schema_validator,
                &topic_type,
                &received,
            )?
            .is_err()
            {
                return Ok(true);
            }
        }
        let sandbox = self.sandbox.as_ref();
        // Accepted or refused, the verdict is in the database now.
        let _verdict =
            processors::validation::process(database, &self.tool, sandbox, &topic_type, &received)?;
        Ok(true)
    }
}
