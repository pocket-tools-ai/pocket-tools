use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

use sandbox::Sandbox;
use schema::JsonSchema;
use tokio::sync::watch;
use tool::Tool;

use crate::{Store, StoreError, ToolData};

pub(crate) struct Shared {
    store: Mutex<Store>,
    pub(crate) schema: Arc<dyn JsonSchema + Send + Sync>,
    pub(crate) sandbox: Arc<dyn Sandbox + Send + Sync>,
    /// Counts writes, so readers know when to look at the store again.
    pub(crate) writes: watch::Sender<u64>,
}

impl Shared {
    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn announce_write(&self) {
        self.writes.send_modify(|count| *count += 1);
    }
}

#[derive(Clone)]
pub struct Node {
    shared: Arc<Shared>,
}

impl Node {
    pub fn open(
        database: &Path,
        key: &[u8; 32],
        schema: Arc<dyn JsonSchema + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Result<Self, StoreError> {
        Ok(Self::with_store(
            Store::open(database, key)?,
            schema,
            sandbox,
        ))
    }

    pub fn with_store(
        store: Store,
        schema: Arc<dyn JsonSchema + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        Node {
            shared: Arc::new(Shared {
                store: Mutex::new(store),
                schema,
                sandbox,
                writes: watch::channel(0).0,
            }),
        }
    }

    /// The data of one tool on this device. Tools with the same rules share
    /// it, however different they look.
    pub fn tool(&self, tool: Arc<Tool>) -> ToolData {
        ToolData::new(tool, self.shared.clone())
    }
}
