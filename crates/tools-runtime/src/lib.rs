//! The person's tools on this device: which are installed, installing and
//! removing them, the version each runs, the network of each while it is
//! open, and the calls one makes to another. Each tool alone is `tool-node`'s;
//! this holds all of them, and is what an app, or a program with no screen,
//! is built on.
//!
//! It shows nothing and waits for nobody. What only the person can decide,
//! such as which tools may answer a call, it answers with (`DecisionNeeded`):
//! an app asks them in a dialog, a program without a screen goes by a rule of
//! its own, and either makes the call again.

mod data_folder;
mod personal_space;
mod runtime;
#[cfg(feature = "testing")]
pub mod testing;

pub use data_folder::DataFolder;
pub use personal_space::{Permission, PersonalSpaceError};
pub use runtime::{
    AllowedForNow, AvatarChange, BridgedCallError, BridgedCallPermissions, CallTargets,
    CallingTool, DataCopy, DecisionNeeded, FetchSharedBundleError, IdentityPermission,
    InstalledTool, PublishedCheck, PublishedTool, ToolEvent, ToolEventKind, ToolInfo, ToolsChange,
    ToolsRuntime, ToolsRuntimeError, ToolsSnapshot, UndecidedCall, VersionInfo, run_blocking,
};
pub use tool_node::{ChangeRequestInfo, RequestBundles};
