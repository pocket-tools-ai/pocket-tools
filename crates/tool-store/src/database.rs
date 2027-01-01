use std::{
    error::Error,
    path::Path,
    str::FromStr,
    sync::{Arc, Mutex, MutexGuard},
};

use rusqlite::{Connection, Row};

use super::{StoreError, operations, stored_blobs, topics, versions};

pub struct Database {
    pub(crate) connection: Connection,
}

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

    /// So that an app killed halfway leaves no operation ingested but never
    /// validated.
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

/// More than rusqlite keeps by default: the stores have more queries than that.
const QUERIES_KEPT: usize = 128;

impl Database {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Ok(Connection::open(path).and_then(Self::prepared)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Ok(Connection::open_in_memory().and_then(Self::prepared)?)
    }

    pub fn copy_in_memory(&self) -> Result<Self, StoreError> {
        let mut copy = Connection::open_in_memory()?;
        // -1 copies every page in one step.
        rusqlite::backup::Backup::new(&self.connection, &mut copy)?.step(-1)?;
        copy.set_prepared_statement_cache_capacity(QUERIES_KEPT);
        Ok(Database { connection: copy })
    }

    fn prepared(connection: Connection) -> rusqlite::Result<Self> {
        connection.execute_batch(topics::SCHEMA)?;
        connection.execute_batch(operations::queries::SCHEMA)?;
        connection.execute_batch(versions::store::SCHEMA)?;
        versions::store::add_missing_columns(&connection)?;
        connection.execute_batch(stored_blobs::SCHEMA)?;
        connection.set_prepared_statement_cache_capacity(QUERIES_KEPT);
        Ok(Database { connection })
    }
}

pub(crate) fn hex_column<T>(row: &Row<'_>, index: usize) -> rusqlite::Result<T>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    row.get::<_, String>(index)?
        .parse()
        .map_err(|error| corrupt_column_error(index, error))
}

pub(crate) fn hex_column_if_written<T>(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<T>>
where
    T: FromStr,
    T::Err: Error + Send + Sync + 'static,
{
    row.get::<_, Option<String>>(index)?
        .map(|hex| {
            hex.parse()
                .map_err(|error| corrupt_column_error(index, error))
        })
        .transpose()
}

pub(crate) fn corrupt_column_error(
    index: usize,
    error: impl Error + Send + Sync + 'static,
) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(error))
}
