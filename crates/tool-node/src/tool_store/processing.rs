use std::collections::HashMap;

use super::ToolStore;
use crate::{
    Database, NodeError, Rejection, Status,
    processors::{self, dependencies::Verdict},
};

impl ToolStore {
    /// Pushes every unfinished operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it.
    pub(super) fn run_processors(
        &self,
        database: &Database,
    ) -> Result<HashMap<String, Rejection>, NodeError> {
        let mut rejections = HashMap::new();
        loop {
            let mut any_became_final = false;
            for hash in database.unfinished()? {
                let Some(rejection) = self.process(database, &hash)? else {
                    continue;
                };
                any_became_final = true;
                if let Err(rejection) = rejection {
                    rejections.insert(hash, rejection);
                }
            }
            if !any_became_final {
                return Ok(rejections);
            }
        }
    }

    /// `None` while the operation still waits for what it depends on.
    fn process(
        &self,
        database: &Database,
        hash: &str,
    ) -> Result<Option<Result<(), Rejection>>, NodeError> {
        let Some(received) = database.op(hash)? else {
            return Ok(None);
        };
        let Some(topic_type) = database.topic_type(&received.topic)? else {
            return Ok(None);
        };
        // One that passed the schema step already passed the ones before it.
        if received.status == Status::Received {
            match processors::dependencies::process(database, &received)? {
                Verdict::Waiting => return Ok(None),
                Verdict::Rejected(rejection) => return Ok(Some(Err(rejection.into()))),
                Verdict::Ready => {}
            }
            let schema_validator = self.schema_validator.as_ref();
            if let Err(rejection) = processors::schema::process(
                database,
                &self.tool,
                schema_validator,
                &topic_type,
                &received,
            )? {
                return Ok(Some(Err(rejection.into())));
            }
        }
        let sandbox = self.sandbox.as_ref();
        let validated =
            processors::validation::process(database, &self.tool, sandbox, &topic_type, &received)?;
        Ok(Some(validated.map_err(Rejection::from)))
    }
}
