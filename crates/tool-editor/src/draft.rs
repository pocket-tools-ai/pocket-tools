//! The draft of a tool while it is edited: the tool's own files as the last
//! finished change left them, and the version they come after.

use std::sync::Arc;

use tool::{MANIFEST_PATH, Manifest, Tool, ToolBundle, UI_DIR, is_kept_by_the_app};

use crate::templates::{self, letter_icon, manifest_file};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum DraftError {
    #[error("the tool's manifest can't be read: {0}")]
    UnreadableManifest(String),
}

fn own_files(files: &ToolBundle) -> ToolBundle {
    let own = files
        .files()
        .iter()
        .filter(|(path, _)| !is_kept_by_the_app(path))
        .map(|(path, contents)| (path.clone(), contents.clone()))
        .collect();
    ToolBundle::new(own).expect("every path came from a bundle")
}

/// The tool as it was when the editor opened on it: what every draft of
/// it comes after.
#[derive(Clone)]
pub(crate) enum Began {
    Unpublished(Arc<Tool>),
    /// As the version this device runs.
    Published(Arc<Tool>),
}

impl Began {
    pub(crate) fn tool(&self) -> &Arc<Tool> {
        match self {
            Began::Unpublished(tool) | Began::Published(tool) => tool,
        }
    }

    /// These files as the version the tool would have next.
    pub(crate) fn next_version(&self, files: ToolBundle) -> ToolBundle {
        match self {
            // Nothing was published under the rules it had until now, so
            // there are none for its first version to come after: it is
            // the same author's tool, beginning with these rules.
            Began::Unpublished(tool) => {
                let genesis = tool.genesis();
                files.made_by(genesis.author, genesis.nonce)
            }
            Began::Published(running) => files.as_version_after(running),
        }
    }
}

#[derive(Clone)]
pub struct Draft {
    pub(crate) began: Began,
    // Never one the app keeps: the app puts those in when the draft becomes
    // a version.
    files: ToolBundle,
    /// Until it is renamed or changed, the first change names it too.
    placeholder_name: bool,
}

impl Draft {
    /// `running` is the version of the tool this device runs.
    pub fn of(running: Arc<Tool>) -> Self {
        Self::since(Began::Published(running))
    }

    /// `made` is a tool this device made and has not published: the draft
    /// is of its first version.
    pub fn of_a_new_tool(made: Arc<Tool>) -> Self {
        Self::since(Began::Unpublished(made))
    }

    fn since(began: Began) -> Self {
        Draft {
            files: own_files(began.tool().bundle()),
            began,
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

    /// The draft as the version the tool would have next, with what the
    /// app keeps in it.
    pub fn next_version(&self) -> ToolBundle {
        self.next_version_of(self.files.clone())
    }

    /// Other files, such as an attempt's, as the version the tool would
    /// have next.
    pub fn next_version_of(&self, files: ToolBundle) -> ToolBundle {
        self.began.next_version(files)
    }

    /// Also false when changes undid each other.
    pub fn is_changed(&self) -> bool {
        self.files != own_files(self.began.tool().bundle())
    }

    /// Rules are the same for everyone who has the tool: only its author
    /// can change them.
    pub fn changes_rules(&self) -> bool {
        self.files.parts().rules != self.began.tool().rules_hash()
    }

    /// A tool made from nothing that nothing was made of yet, whatever it
    /// was named since.
    pub fn is_blank(&self) -> bool {
        matches!(self.began, Began::Unpublished(_)) && templates::is_blank(&self.files)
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

    fn manifest(&self) -> Result<Manifest, DraftError> {
        let unreadable = |why: String| DraftError::UnreadableManifest(why);
        let written = self.files.files().get(MANIFEST_PATH);
        let written =
            written.ok_or_else(|| unreadable(format!("{MANIFEST_PATH} does not exist")))?;
        serde_json::from_slice(written).map_err(|why| unreadable(why.to_string()))
    }

    /// While a change leaves the manifest unreadable, the name the tool had
    /// when the editor opened on it.
    pub fn name(&self) -> String {
        self.manifest()
            .map(|manifest| manifest.name)
            .unwrap_or_else(|_| self.began.tool().manifest.name.clone())
    }

    /// At once: no model is asked. An icon that is still the first letter of
    /// the old name becomes the first letter of the new one.
    pub fn rename(&mut self, name: &str) -> Result<(), DraftError> {
        let mut manifest = self.manifest()?;
        let mut files = self.files.files().clone();
        let icon = format!("{UI_DIR}{}", manifest.icon);
        if files.get(&icon).map(Vec::as_slice) == Some(letter_icon(&manifest.name).as_bytes()) {
            files.insert(icon, letter_icon(name).into_bytes());
        }
        manifest.name = name.to_string();
        files.insert(MANIFEST_PATH.to_string(), manifest_file(&manifest));
        self.files = ToolBundle::new(files).expect("every path came from a bundle");
        self.placeholder_name = false;
        Ok(())
    }
}
