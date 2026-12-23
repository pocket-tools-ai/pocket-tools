//! The draft of a tool while it is edited: the tool's own files as the last
//! finished change left them, and the version they come after.

use std::sync::Arc;

use tool::{Tool, ToolBundle, is_kept_by_the_app};

use crate::templates::{self, letter_icon};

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
    /// What the tool was called when the editor opened on it.
    was_called: String,
    name: String,
    // Never one the app keeps: the app puts those in when the draft becomes
    // a version.
    files: ToolBundle,
    /// Until it is renamed or changed, the first change names it too.
    placeholder_name: bool,
}

impl Draft {
    /// `running` is the version of the tool this device runs, called `name`.
    pub fn of(running: Arc<Tool>, name: &str) -> Self {
        Self::since(Began::Published(running), name)
    }

    /// `made` is a tool this device made and has not published: the draft
    /// is of its first version.
    pub fn of_a_new_tool(made: Arc<Tool>, name: &str) -> Self {
        Self::since(Began::Unpublished(made), name)
    }

    fn since(began: Began, name: &str) -> Self {
        Draft {
            was_called: name.to_string(),
            name: name.to_string(),
            files: own_files(began.tool().bundle()),
            began,
            placeholder_name: false,
        }
    }

    /// Starts from these files and this name rather than the version's: the
    /// draft is a change request on it, and it is changed as long as it
    /// differs.
    pub fn with(mut self, name: &str, files: &ToolBundle) -> Self {
        self.name = name.to_string();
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
        self.name != self.was_called || self.files != own_files(self.began.tool().bundle())
    }

    /// Whether it changes what is the same for everyone who has the tool, and
    /// so its author's alone to change: its rules and its name.
    pub fn is_for_everyone(&self) -> bool {
        self.name != self.was_called || self.files.rules_hash() != self.began.tool().rules_hash()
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
    pub(crate) fn becomes(&mut self, name: Option<&str>, files: ToolBundle) -> bool {
        let mut changed = files != self.files;
        if changed {
            self.files = files;
            self.placeholder_name = false;
        }
        if let Some(name) = name.filter(|name| *name != self.name) {
            self.rename(name);
            changed = true;
        }
        changed
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// At once: no model is asked. An icon that is still the first letter of
    /// the old name becomes the first letter of the new one.
    pub fn rename(&mut self, name: &str) {
        let letter = letter_icon(&self.name);
        if self.files.icon().map(Vec::as_slice) == Some(letter.as_bytes()) {
            self.files = self.files.clone().with_icon(letter_icon(name));
        }
        self.name = name.to_string();
        self.placeholder_name = false;
    }
}
