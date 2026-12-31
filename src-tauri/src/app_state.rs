//! On Android a push is handled in the app's process, whether the app is open or not:
//! whoever comes first opens the tools and the other shares them, since two on the same
//! databases would trip over each other.

use std::sync::{Arc, Mutex};

use tokio::sync::{OnceCell, mpsc::UnboundedReceiver};

use tools_runtime::{ToolEvent, ToolsRuntime, ToolsRuntimeError};

use crate::{filesystem::FileSystem, notifications::NotifiedOperations};

pub struct AppState {
    pub tools: ToolsRuntime,
    pub notified: NotifiedOperations,
    #[cfg(mobile)]
    pub supabase: Option<supabase_relay::Supabase>,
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
    pub async fn get_or_open(files: FileSystem) -> Result<&'static AppState, AppStateError> {
        APP_STATE.get_or_try_init(|| AppState::open(files)).await
    }

    async fn open(files: FileSystem) -> Result<AppState, AppStateError> {
        let data_folder = files.tools_data_folder()?;
        let supabase = crate::supabase(data_folder.credentials()?);
        let relays = supabase.as_ref().map(supabase_relay::Supabase::relays);
        let invite_links = supabase
            .clone()
            .map(|supabase| Arc::new(supabase) as Arc<dyn tool_relay::InviteLinks>);
        let (tools, tool_events) =
            ToolsRuntime::open_in(data_folder, relays, invite_links, crate::iroh_relay()).await?;
        // Until the page says those it sees, which a push alone never brings.
        tools.set_preferred_languages(sys_locale::get_locales().collect());
        // The rest works without it.
        if let Err(error) = crate::identity_tool::create_identity_tool_once(&tools).await {
            log::error!("The identity tool could not be made: {error}");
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

    /// `None` for all but the first to ask.
    pub fn take_tool_events(&self) -> Option<UnboundedReceiver<ToolEvent>> {
        self.tool_events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }
}
