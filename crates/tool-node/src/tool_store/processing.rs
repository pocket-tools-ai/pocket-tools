use super::ToolStore;
use tool::VERSIONS_TOPIC_TYPE;

use crate::{
    Database, NodeError, Status, StoredOp,
    processors::{self, CausalPast, Verdict},
    versions,
};

// Why a step refused is not kept: nothing reads it, only the status.
macro_rules! step {
    ($verdict:expr) => {
        match $verdict {
            Verdict::Ready => {}
            Verdict::Waiting => return Ok(Verdict::Waiting),
            Verdict::Rejected(_) => return Ok(Verdict::Rejected(())),
        }
    };
}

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
    /// it still waits for what it depends on. Its status is written here and
    /// nowhere else.
    fn process(&self, database: &Database, hash: &str) -> Result<bool, NodeError> {
        let Some(received) = database.op(hash)? else {
            return Ok(false);
        };
        let Some(topic_type) = database.topic_type(&received.topic)? else {
            return Ok(false);
        };
        let verdict = if topic_type == VERSIONS_TOPIC_TYPE {
            self.judge_version(database, &received)?
        } else {
            self.judge(database, &topic_type, &received)?
        };
        let status = match verdict {
            Verdict::Waiting => return Ok(false),
            Verdict::Ready => Status::Valid,
            Verdict::Rejected(()) => Status::Rejected,
        };
        database.set_status(&received.op.hash, status)?;
        Ok(true)
    }

    /// An operation of the tool's own topics, step by step: first of all the
    /// rules it is judged under, the ones it names, which the author may not
    /// have published yet as far as this device knows.
    fn judge(
        &self,
        database: &Database,
        topic_type: &str,
        received: &StoredOp,
    ) -> Result<Verdict<()>, NodeError> {
        let in_order = versions::rules_in_order(database, &self.tool, self.genesis())?;
        step!(processors::rules::find(&self.tool, &in_order, received));
        step!(processors::dependencies::check(database, received)?);
        step!(processors::rules::check_dependencies(
            database, &in_order, received
        )?);
        let causal_past = CausalPast {
            database,
            deps: &received.op.deps,
        };
        step!(
            self.tool
                .validate(topic_type, &received.op, &causal_past)
                .map_or_else(Verdict::Rejected, |()| Verdict::Ready)
        );
        Ok(Verdict::Ready)
    }

    /// A version the author published: judged by the app's own rules, the
    /// same whatever the tool's. Like any operation, it waits for the one
    /// before it in its author's log, and is refused if that one was.
    fn judge_version(
        &self,
        database: &Database,
        received: &StoredOp,
    ) -> Result<Verdict<()>, NodeError> {
        step!(processors::dependencies::check(database, received)?);
        step!(
            versions::check(database, &self.tool, self.genesis(), &received.op)?
                .map_or_else(Verdict::Rejected, |()| Verdict::Ready)
        );
        Ok(Verdict::Ready)
    }
}
