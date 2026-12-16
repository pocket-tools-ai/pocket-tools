//! The draft of a tool while it is edited: the tool's own files as the last
//! finished change left them, and the version they come after.

use std::sync::Arc;

use tool::{GENESIS_PATH, HISTORY_DIR, Tool, ToolBundle};

use crate::{EditorError, templates};

const MANIFEST: &str = "manifest.json";

/// The genesis and the earlier rules are the app's to write: whatever a
/// version's files say, the app puts its own in.
pub(crate) fn kept_by_the_app(path: &str) -> bool {
    path == GENESIS_PATH || path.starts_with(HISTORY_DIR)
}

fn own_files(files: &ToolBundle) -> ToolBundle {
    let own = files
        .files()
        .iter()
        .filter(|(path, _)| !kept_by_the_app(path))
        .map(|(path, contents)| (path.clone(), contents.clone()))
        .collect();
    ToolBundle::new(own).expect("every path came from a bundle")
}

pub struct Draft {
    /// The version the draft began as, and comes after.
    pub(crate) running: Arc<Tool>,
    // Never one the app keeps: the app puts those in when the draft becomes
    // a version.
    files: ToolBundle,
    /// Until it is renamed or changed, the first change names it too.
    placeholder_name: bool,
}

impl Draft {
    /// `running` is the version of the tool this device runs.
    pub fn of(running: Arc<Tool>) -> Self {
        Draft {
            files: own_files(running.bundle()),
            running,
            placeholder_name: false,
        }
    }

    /// Starts from these files rather than the version's: the draft is a
    /// change request on it, and it is changed as long as it differs.
    pub fn with_files(mut self, files: &ToolBundle) -> Self {
        self.files = own_files(files);
        self
    }

    /// For a tool whose name only holds its place, such as a blank one: the
    /// coding model names it with the first change, unless it is renamed
    /// first.
    pub fn with_placeholder_name(mut self) -> Self {
        self.placeholder_name = true;
        self
    }

    pub fn files(&self) -> &ToolBundle {
        &self.files
    }

    /// Also false when changes undid each other.
    pub fn is_changed(&self) -> bool {
        self.files != own_files(self.running.bundle())
    }

    pub(crate) fn has_placeholder_name(&self) -> bool {
        self.placeholder_name
    }

    /// What a request that finished left of the draft. Says whether it is
    /// other than before.
    pub(crate) fn becomes(&mut self, files: ToolBundle) -> bool {
        let changed = files != self.files;
        if changed {
            self.files = files;
            self.placeholder_name = false;
        }
        changed
    }

    pub fn name(&self) -> String {
        let manifest = self.files.files().get(MANIFEST);
        let manifest: serde_json::Value = manifest
            .and_then(|manifest| serde_json::from_slice(manifest).ok())
            .unwrap_or_default();
        manifest["name"].as_str().unwrap_or_default().to_string()
    }

    /// At once: no model is asked. An icon that is still the first letter of
    /// the old name becomes the first letter of the new one.
    pub fn rename(&mut self, name: &str) -> Result<(), EditorError> {
        fn unreadable(why: impl ToString) -> EditorError {
            EditorError::UnreadableManifest(why.to_string())
        }
        let mut files = self.files.files().clone();
        let text = files
            .get(MANIFEST)
            .ok_or_else(|| unreadable(format!("{MANIFEST} does not exist")))?;
        let mut manifest: serde_json::Value = serde_json::from_slice(text).map_err(unreadable)?;
        if !manifest.is_object() {
            return Err(unreadable("it is not an object"));
        }
        let old_name = manifest["name"].as_str().unwrap_or_default().to_string();
        let icon = manifest["icon"].as_str().map(str::to_string);
        manifest["name"] = name.into();
        files.insert(MANIFEST.to_string(), format!("{manifest:#}\n").into_bytes());
        if let Some(icon) = icon
            && files.get(&icon).map(Vec::as_slice)
                == Some(templates::letter_icon(&old_name).as_bytes())
        {
            files.insert(icon, templates::letter_icon(name).into_bytes());
        }
        self.files = ToolBundle::new(files).expect("every path came from a bundle");
        self.placeholder_name = false;
        Ok(())
    }
}
