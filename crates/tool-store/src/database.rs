use std::{
    error::Error,
    path::Path,
    str::FromStr,
    sync::{Arc, Mutex, MutexGuard},
};

use rusqlite::{Connection, Row};

use super::{StoreError, operations, stored_blobs, topics, versions};

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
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

    /// Everything `work` writes is kept, or none of it is: whoever opens
    /// the database after the app stopped halfway finds no operation taken
    /// in and not yet validated.
    pub(crate) fn in_one_transaction<T>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut database = self.lock();
        let transaction = database.connection.transaction()?;
        let done = work(&transaction)?;
        transaction.commit()?;
        Ok(done)
    }
}

/// Each query is compiled once and kept: the stores have more of them than
/// rusqlite keeps unless told.
const QUERIES_KEPT: usize = 128;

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
        copy.set_prepared_statement_cache_capacity(QUERIES_KEPT);
        Ok(Database { connection: copy })
    }

    fn prepared(connection: Connection) -> Result<Self, DatabaseError> {
        connection.execute_batch(topics::SCHEMA)?;
        connection.execute_batch(operations::queries::SCHEMA)?;
        connection.execute_batch(versions::store::SCHEMA)?;
        connection.execute_batch(stored_blobs::SCHEMA)?;
        connection.set_prepared_statement_cache_capacity(QUERIES_KEPT);
        Ok(Database { connection })
    }
}

/// The hash, key or id written as hex in column `index`, which only this
/// database wrote.
pub(crate) fn hex_column<T>(row: &Row<'_>, index: usize) -> rusqlite::Result<T>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    row.get::<_, String>(index)?
        .parse()
        .map_err(|error| not_as_written(index, error))
}

/// As `hex_column`, for a column that may hold nothing.
pub(crate) fn hex_column_if_written<T>(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<T>>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    row.get::<_, Option<String>>(index)?
        .map(|hex| hex.parse().map_err(|error| not_as_written(index, error)))
        .transpose()
}

pub(crate) fn not_as_written(
    index: usize,
    error: impl Error + Send + Sync + 'static,
) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(error))
}
