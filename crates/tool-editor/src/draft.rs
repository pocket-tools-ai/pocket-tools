//! The draft of a tool while it is edited: the tool's own files as the last
//! finished change left them, and the version they come after.

use std::sync::Arc;

use tool::{NetworkId, Problem, Tool, ToolBundle, is_written_only_by_the_app};

use crate::{
    blank,
    changed_tools::{ChangedTool, ChangedTools},
    merge::merge,
    naming::renamed,
};

pub(crate) fn own_files(files: &ToolBundle) -> ToolBundle {
    let own = files
        .files()
        .iter()
        .filter(|(path, _)| !is_written_only_by_the_app(path))
        .map(|(path, contents)| (path.clone(), contents.clone()))
        .collect();
    ToolBundle::new(own).expect("every path came from a bundle")
}

/// The tool as it was when the editor opened on it: what every draft of
/// it comes after.
#[derive(Clone)]
pub(crate) enum DraftBase {
    Unpublished(Arc<Tool>),
    /// As the version this device runs.
    Published(Arc<Tool>),
}

impl DraftBase {
    pub(crate) fn tool(&self) -> &Arc<Tool> {
        match self {
            DraftBase::Unpublished(tool) | DraftBase::Published(tool) => tool,
        }
    }

    /// These files as the version the tool would have next.
    pub(crate) fn next_version(&self, files: ToolBundle) -> ToolBundle {
        match self {
            // Nothing was published under the rules it had until now, so
            // there are none for its first version to come after: it is
            // the same author's tool, beginning with these rules.
            DraftBase::Unpublished(tool) => {
                let genesis = tool.genesis();
                files.made_by(genesis.author, genesis.nonce)
            }
            DraftBase::Published(running) => files.as_version_after(running),
        }
    }
}

#[derive(Clone)]
pub struct Draft {
    pub(crate) base: DraftBase,
    // Never one the app keeps: the app puts those in when the draft becomes
    // a version.
    files: ToolBundle,
    /// The person's other tools that change with this one, for it to call
    /// their functions.
    pub(crate) changed_tools: ChangedTools,
    /// Until it is renamed or changed, the first change names it too.
    placeholder_name: bool,
}

impl Draft {
    /// `running` is the version of the tool this device runs.
    pub fn of(running: Arc<Tool>) -> Self {
        Self::from_base(DraftBase::Published(running))
    }

    /// `made` is a tool this device made and has not published: the draft
    /// is of its first version.
    pub fn of_a_new_tool(made: Arc<Tool>) -> Self {
        Self::from_base(DraftBase::Unpublished(made))
    }

    fn from_base(base: DraftBase) -> Self {
        Draft {
            files: own_files(base.tool().bundle()),
            base,
            changed_tools: ChangedTools::default(),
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
        self.base.tool().network_id()
    }

    pub fn changed_tools(&self) -> impl Iterator<Item = &ChangedTool> {
        self.changed_tools.values()
    }

    /// Its change is saved: it is no longer one of this draft's.
    pub fn remove_changed_tool(&mut self, tool_id: &NetworkId) {
        self.changed_tools.remove(tool_id);
    }

    /// The draft as the version the tool would have next, with what the
    /// app keeps in it.
    pub fn next_version(&self) -> ToolBundle {
        self.next_version_of(self.files.clone())
    }

    /// Other files, such as an attempt's, as the version the tool would
    /// have next.
    pub fn next_version_of(&self, files: ToolBundle) -> ToolBundle {
        self.base.next_version(files)
    }

    /// The draft's files on the version that is on this device now: what the
    /// tool got since the editor opened on it stays, but where both changed
    /// the same file, which is as the draft has it.
    pub fn files_on(&self, now: &Tool) -> ToolBundle {
        let merged = merge(self.base.tool().bundle(), now.bundle(), &self.files);
        let mut files = merged.files.files().clone();
        for conflict in merged.conflicts {
            match conflict.request {
                Some(contents) => files.insert(conflict.path, contents),
                None => files.remove(&conflict.path),
            };
        }
        ToolBundle::new(files).expect("every path came from a bundle")
    }

    /// Also false when changes undid each other.
    pub fn is_changed(&self) -> bool {
        self.files != own_files(self.base.tool().bundle())
    }

    /// A tool made from nothing that nothing was made of yet, whatever it
    /// was named since.
    pub fn is_blank(&self) -> bool {
        matches!(self.base, DraftBase::Unpublished(_)) && blank::is_blank(&self.files)
    }

    pub(crate) fn has_placeholder_name(&self) -> bool {
        self.placeholder_name
    }

    /// What a request that finished left of the draft. Says whether it is
    /// other than before.
    pub(crate) fn replace_files_and_changed_tools(
        &mut self,
        files: ToolBundle,
        changed_tools: ChangedTools,
    ) -> bool {
        self.changed_tools = changed_tools;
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
            |_| self.base.tool().name().to_string(),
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
