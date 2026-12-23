//! Where each of a tool's files is in its bundle, said once: everything else
//! names a file by its path inside the part it is in.

/// The path of one of the files of the tool's page: `ui!("index.html")`.
#[macro_export]
macro_rules! ui {
    ($path:literal) => {
        concat!("ui/", $path)
    };
}

/// The path of one of the files of its rules, after the topic type it is for:
/// `rules!("items/topic.json")`.
#[macro_export]
macro_rules! rules {
    ($path:literal) => {
        concat!("rules/topics/", $path)
    };
}

/// The path of what shows an operation as a notification, after the topic
/// type and the operation type it is for: `notification!("items/add-item.js")`.
#[macro_export]
macro_rules! notification {
    ($path:literal) => {
        concat!("notifications/", $path)
    };
}

/// `ui!`, for a path that is not known until the app runs.
pub fn ui_path(path: &str) -> String {
    format!("{}{path}", ui!(""))
}

/// Where the rules of an operation type are.
pub fn op_type_path(topic_type: &str, op_type: &str) -> String {
    format!("{}{topic_type}/ops/{op_type}", rules!(""))
}

/// The files the tool's page is made of: what its frame can load.
pub(crate) const UI_DIR: &str = ui!("");
pub(crate) const NOTIFICATIONS_DIR: &str = notification!("");
pub(crate) const ICON_PATH: &str = ui!("icon.svg");
/// How the tool is built, for whoever changes it next.
pub(crate) const AGENTS_PATH: &str = "AGENTS.md";
// Not among the rules, though it is about them: a tool that says more of
// what it means still has the same ones.
pub(crate) const SCENARIOS_PATH: &str = "scenarios.json";
