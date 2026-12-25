//! What the app and a push's handler share. On Android a push is handled in
//! the app's process, whether the app is open or not, so whoever comes first
//! opens the device's tools, and the other takes them: two
//! of them on the same databases would trip over each other.

use std::sync::Mutex;

use tokio::sync::{OnceCell, mpsc::UnboundedReceiver};

use tools_runtime::{ToolEvent, ToolsRuntime, ToolsRuntimeError};

use crate::{filesystem::FileSystem, notifications::NotifiedOperations};

pub struct AppState {
    pub tools: ToolsRuntime,
    pub notified: NotifiedOperations,
    /// Where the device registers for pushes, which only a phone does.
    #[cfg(mobile)]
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
    Tools(#[from] ToolsRuntimeError),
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
        let data_folder = files.tools_data_folder()?;
        let supabase = crate::supabase(data_folder.credentials()?);
        let relays = supabase.as_ref().map(supabase_relay::Supabase::relays);
        let (tools, tool_events) =
            ToolsRuntime::open_in(data_folder, relays, crate::iroh_relay()).await?;
        // Without it the rest still works: the tools are there, and those that
        // ask who the person is are told nobody answers.
        if let Err(error) = crate::identity_tool::install_or_update_identity_tool(&tools).await {
            log::error!("The identity tool could not be installed: {error}");
        }
        let notified = NotifiedOperations::open(&files.notified_operations_path()).await?;
        Ok(AppState {
            tools,
            notified,
            #[cfg(mobile)]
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
