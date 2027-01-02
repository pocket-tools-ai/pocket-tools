//! It shows nothing and waits for nobody: what only the person can decide it
//! answers with (`DecisionNeeded`), and whoever uses it makes the call again.

mod data_folder;
mod personal_space;
mod runtime;
#[cfg(feature = "testing")]
pub mod testing;

pub use data_folder::DataFolder;
pub use personal_space::{Permission, PersonalSpaceError};
pub use runtime::{
    AllowedForNow, AvatarChange, BridgedCallError, BridgedCallPermissions, BrokenTool, CallTargets,
    CheckedTool, ConfirmedChange, DataCopy, DecisionNeeded, ExternalDomainError,
    ExternalDomainIcon, ExternalDomainPermission, ExternalDomainToDecide, ExternalPage,
    ExternalPageId, FetchSharedBundleError, GroupCopy, HttpResponse, IdentityPermission,
    InstalledTool, InviteLinksError, MyChangeRequest, OpenedInvite, PersonsDecisions,
    PublishedCheck, RequestWording, ToolAuthors, ToolEvent, ToolEventKind, ToolInfo, ToolToEdit,
    ToolsChange, ToolsRuntime, ToolsRuntimeError, ToolsSnapshot, UndecidedCall, run_blocking,
};
pub use tool_node::{
    AuthorInfo, AuthorRequestInfo, BundlesToMerge, ChangeRequestInfo, ChangeRequestNews,
};
