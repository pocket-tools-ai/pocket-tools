use std::sync::Arc;

use tool::{PreferredLanguages, Problem, Tool, ToolBundle, ToolId, is_written_only_by_the_app};

use crate::{blank, merge::merge, naming::renamed};

pub(crate) fn own_files(files: &ToolBundle) -> ToolBundle {
    let own = files
        .files()
        .iter()
        .filter(|(path, _)| !is_written_only_by_the_app(path))
        .map(|(path, contents)| (path.clone(), contents.clone()))
        .collect();
    ToolBundle::new(own).expect("every path came from a bundle")
}

#[derive(Clone)]
pub(crate) enum DraftBase {
    Unpublished(Arc<Tool>),
    Published(Arc<Tool>),
}

impl DraftBase {
    pub(crate) fn tool(&self) -> &Arc<Tool> {
        match self {
            DraftBase::Unpublished(tool) | DraftBase::Published(tool) => tool,
        }
    }

    pub(crate) fn next_version(&self, files: ToolBundle) -> ToolBundle {
        match self {
            // Nothing was published under the rules it had until now, so
            // there are none for its first version to come after: it is
            // the same author's tool, beginning with these rules.
            DraftBase::Unpublished(tool) => {
                let genesis = tool.genesis();
                files.with_genesis_of(genesis.author, genesis.nonce)
            }
            DraftBase::Published(running) => files.as_version_after(running),
        }
    }
}

#[derive(Clone)]
pub struct Draft {
    pub(crate) base: DraftBase,
    // Never one the app keeps: those go in when the draft becomes a version.
    pub(crate) files: ToolBundle,
    /// The model names it with the first change, unless the person does before.
    pub(crate) has_placeholder_name: bool,
    /// What keeps its files from compiling, until a change repairs them.
    pub(crate) problems: Vec<Problem>,
}

impl Draft {
    pub fn of(running: Arc<Tool>) -> Self {
        Self::from_base(DraftBase::Published(running))
    }

    pub fn of_a_new_tool(made: Arc<Tool>) -> Self {
        Self::from_base(DraftBase::Unpublished(made))
    }

    fn from_base(base: DraftBase) -> Self {
        Draft {
            files: own_files(base.tool().bundle()),
            base,
            has_placeholder_name: false,
            problems: Vec::new(),
        }
    }

    /// `running` is only what still works of the tool, or all of it without `problems`.
    pub fn with_problems(mut self, problems: Vec<Problem>) -> Self {
        self.problems = problems;
        self
    }

    pub fn is_broken(&self) -> bool {
        !self.problems.is_empty()
    }

    pub fn with_files(mut self, files: &ToolBundle) -> Self {
        self.files = own_files(files);
        self
    }

    pub fn with_placeholder_name(mut self) -> Self {
        self.has_placeholder_name = true;
        self
    }

    pub fn files(&self) -> &ToolBundle {
        &self.files
    }

    pub fn tool_id(&self) -> ToolId {
        self.base.tool().id()
    }

    pub fn next_version(&self) -> ToolBundle {
        self.base.next_version(self.files.clone())
    }

    /// A file both changed is as the draft has it.
    pub fn merge_onto_current_version(&self, now: &Tool) -> ToolBundle {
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

    pub fn is_blank(&self) -> bool {
        matches!(self.base, DraftBase::Unpublished(_)) && blank::is_blank(&self.files)
    }

    /// Says whether the files changed.
    pub(crate) fn replace_files(&mut self, files: ToolBundle) -> bool {
        let changed = files != self.files;
        if changed {
            self.files = files;
            self.has_placeholder_name = false;
            // Only what passed the check gets here.
            self.problems.clear();
        }
        changed
    }

    /// If the manifest can't be read, the name the tool had when the editor opened.
    pub fn name(&self) -> String {
        let manifest = self.files.manifest();
        manifest.map_or_else(
            |_| self.base.tool().name().to_string(),
            |manifest| manifest.name,
        )
    }

    pub fn name_for(&self, preferred: &PreferredLanguages) -> String {
        let manifest = self.files.manifest();
        manifest.map_or_else(
            |_| self.name(),
            |manifest| manifest.name_for(preferred).to_string(),
        )
    }

    pub fn rename(&mut self, name: &str) -> Result<(), Problem> {
        self.files = renamed(&self.files, &self.name(), name)?;
        self.has_placeholder_name = false;
        Ok(())
    }
}
