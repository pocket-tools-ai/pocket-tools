use std::{ops::Deref, path::Path, str::FromStr, time::Duration};

use p2panda::{Credentials, NodeBuilder};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};

use crate::ToolNodeError;

/// A p2panda node on its own encrypted database, both closed together.
pub struct P2pandaNode {
    node: p2panda::Node,
    pool: SqlitePool,
}

impl P2pandaNode {
    /// `database` is encrypted with `key`. `configure` adds what this node
    /// needs beyond its network and identity.
    pub async fn spawn(
        network_id: [u8; 32],
        credentials: &Credentials,
        database: &Path,
        key: &[u8; 32],
        configure: impl FnOnce(NodeBuilder) -> NodeBuilder,
    ) -> Result<Self, ToolNodeError> {
        let pool = open_database(database, key).await?;
        let builder = p2panda::Node::builder()
            .network_id(network_id)
            .credentials(credentials.clone())
            .database_pool(pool.clone());
        let node = configure(builder)
            .spawn()
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        Ok(P2pandaNode { node, pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn close(&self) {
        // Dropping the node leaves its connection open, so close it here.
        if let Ok(endpoint) = self.node.endpoint()
            && let Ok(iroh_endpoint) = endpoint.endpoint().await
        {
            let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
        }
        // Its worker threads would otherwise outlive the node, still holding
        // the encrypted database when the process exits.
        self.pool.close().await;
    }
}

impl Deref for P2pandaNode {
    type Target = p2panda::Node;

    fn deref(&self) -> &p2panda::Node {
        &self.node
    }
}

async fn open_database(path: &Path, key: &[u8; 32]) -> Result<SqlitePool, ToolNodeError> {
    let database_error = |error: String| ToolNodeError::Database(error);
    let key_hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
        .map_err(|error| database_error(error.to_string()))?
        .create_if_missing(true)
        // Plain text sits in here too, so the file is encrypted like ours.
        .pragma("key", format!("\"x'{key_hex}'\""))
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(|error| database_error(error.to_string()))?;
    p2panda_store::sqlite::run_pending_migrations(&pool)
        .await
        .map_err(|error| database_error(error.to_string()))?;
    Ok(pool)
}
