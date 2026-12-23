use crate::ProblemKind;

/// An SVG: what the launcher shows a tool with.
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
