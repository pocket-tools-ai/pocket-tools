use crate::{ProblemKind, Tool};

/// What people see of a tool: its page and its icon.
#[derive(Clone, Copy)]
pub struct Ui<'a> {
    tool: &'a Tool,
}

impl<'a> Ui<'a> {
    pub(crate) fn of(tool: &'a Tool) -> Self {
        Ui { tool }
    }

    /// What the launcher shows the tool with.
    pub fn icon(self) -> &'a Icon {
        &self.tool.icon
    }

    /// One of the files the page is made of, by its path there, such as
    /// `index.html`: all its frame can load.
    pub fn file(self, path: &str) -> Option<&'a [u8]> {
        self.tool.bundle.ui_file(path).map(Vec::as_slice)
    }
}

/// An SVG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon(String);

impl Icon {
    pub(crate) fn read(file: &[u8]) -> Result<Self, ProblemKind> {
        let svg = std::str::from_utf8(file).map_err(|_| ProblemKind::NotUtf8)?;
        // Whatever shows it is what parses it: this only tells apart a file
        // that is something else.
        if !svg.contains("<svg") {
            return Err(ProblemKind::NotAnSvg);
        }
        Ok(Icon(svg.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
