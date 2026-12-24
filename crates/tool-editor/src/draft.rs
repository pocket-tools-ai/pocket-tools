//! The draft of a tool while it is edited: the tool's own files as the last
//! finished change left them, and the version they come after.

use std::sync::Arc;

use tool::{NetworkId, Problem, Tool, ToolBundle, is_kept_by_the_app};

use crate::{OtherToolDraft, naming::renamed, other_tool_drafts::OtherToolDrafts, templates};

pub(crate) fn own_files(files: &ToolBundle) -> ToolBundle {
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
    /// What was changed in the person's other tools, to connect them.
    pub(crate) others: OtherToolDrafts,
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
            others: OtherToolDrafts::default(),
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

    pub fn tool_id(&self) -> NetworkId {
        self.began.tool().network_id()
    }

    pub fn others(&self) -> &OtherToolDrafts {
        &self.others
    }

    /// The person's other tools, as they are now: what the next request can
    /// see and change.
    pub fn with_others(mut self, on_this_device: Vec<OtherToolDraft>) -> Self {
        self.others.refresh(on_this_device);
        self
    }

    /// What was changed in it is its next version now, or on its way.
    pub fn handed_in(&mut self, other: &NetworkId) {
        self.others.remove(other);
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
    pub(crate) fn becomes(&mut self, files: ToolBundle, others: OtherToolDrafts) -> bool {
        self.others = others;
        let changed = files != self.files;
        if changed {
            self.files = files;
            self.placeholder_name = false;
        }
        changed
    }

    /// While what is brought together from two versions leaves its manifest
    /// unreadable, the one it had when the editor opened on it.
    pub fn name(&self) -> String {
        let manifest = self.files.manifest();
        manifest.map_or_else(
            |_| self.began.tool().name().to_string(),
            |manifest| manifest.name,
        )
    }

    /// At once: no model is asked.
    pub fn rename(&mut self, name: &str) -> Result<(), Problem> {
        self.files = renamed(&self.files, &self.name(), name)?;
        self.placeholder_name = false;
        Ok(())
    }
}
