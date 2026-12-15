use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

use rusqlite::Connection;

use super::{operations, stored_blobs, versions};

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a stored value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// Only the connection: each store keeps the queries of its own tables.
pub struct Database {
    pub(crate) connection: Connection,
}

/// The one database a tool's stores share. Cheap to clone: every clone is
/// the same database.
#[derive(Clone)]
pub(crate) struct SharedDatabase(Arc<Mutex<Database>>);

impl SharedDatabase {
    pub(crate) fn new(database: Database) -> Self {
        SharedDatabase(Arc::new(Mutex::new(database)))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Database> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        Self::prepared(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        Self::prepared(Connection::open_in_memory()?)
    }

    /// Everything in it, copied to a database in memory: what is written
    /// to either from then on is not in the other.
    pub fn copy_in_memory(&self) -> Result<Self, DatabaseError> {
        let mut copy = Connection::open_in_memory()?;
        // Every page in one step: nothing else writes here meanwhile.
        rusqlite::backup::Backup::new(&self.connection, &mut copy)?.step(-1)?;
        Ok(Database { connection: copy })
    }

    fn prepared(connection: Connection) -> Result<Self, DatabaseError> {
        connection.execute_batch(operations::queries::SCHEMA)?;
        connection.execute_batch(versions::store::SCHEMA)?;
        connection.execute_batch(stored_blobs::SCHEMA)?;
        Ok(Database { connection })
    }
}
