//! What the app and a push's handler share. On Android a push is handled in
//! the app's process, whether the app is open or not, so whoever comes first
//! opens the device's node, blobs and tools, and the other takes them: two
//! of them on the same databases would trip over each other.

use std::sync::{Arc, Mutex};

use tokio::sync::{OnceCell, mpsc::UnboundedReceiver};

use crate::{
    app_node::{AppNode, AppNodeError},
    filesystem::FileSystem,
    notifications::NotifiedOperations,
    tools::{ToolEvent, Tools},
};

pub struct AppState {
    pub files: FileSystem,
    pub node: Arc<AppNode>,
    pub blobs: tool_node::Blobs,
    pub tools: Tools,
    pub notified: NotifiedOperations,
    /// Where tools sync and share, and the device registers for pushes.
    pub supabase: Option<supabase_relay::Supabase>,
    /// Taken by the app, which shows what the open tools' networks say;
    /// until then, and in a push's handler, nobody listens.
    tool_events: Mutex<Option<UnboundedReceiver<ToolEvent>>>,
}

#[derive(thiserror::Error, Debug)]
pub enum AppStateError {
    #[error(transparent)]
    Files(#[from] std::io::Error),
    #[error(transparent)]
    Node(#[from] AppNodeError),
    #[error(transparent)]
    Notified(#[from] sqlx::Error),
}

static APP_STATE: OnceCell<AppState> = OnceCell::const_new();

impl AppState {
    /// The device whose data is in `files`, opened if nothing opened it yet.
    pub async fn get_or_open(files: FileSystem) -> Result<&'static AppState, AppStateError> {
        APP_STATE.get_or_try_init(|| AppState::open(files)).await
    }

    async fn open(files: FileSystem) -> Result<AppState, AppStateError> {
        let credentials = files.credentials()?;
        let supabase = crate::supabase(credentials.clone());
        let relays = supabase.as_ref().map(supabase_relay::Supabase::relays);
        let node = Arc::new(AppNode::open(credentials, &files.node_dir()?).await?);
        let blobs = tool_node::Blobs::open(&files.blob_store_dir()).await?;
        let notified = NotifiedOperations::open(&files.notified_operations_path()).await?;
        let (tools, tool_events) = Tools::new(
            files.clone(),
            blobs.clone(),
            node.clone(),
            relays,
            crate::iroh_relay(),
        );
        Ok(AppState {
            files,
            node,
            blobs,
            tools,
            notified,
            supabase,
            tool_events: Mutex::new(Some(tool_events)),
        })
    }

    /// What the open tools' networks say, for the one who shows it: the
    /// first to ask.
    pub fn take_tool_events(&self) -> Option<UnboundedReceiver<ToolEvent>> {
        self.tool_events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }
}
