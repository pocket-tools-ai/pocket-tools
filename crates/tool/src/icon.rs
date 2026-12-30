use crate::ProblemKind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Icon(String);

impl Icon {
    pub(crate) fn read(file: &[u8]) -> Result<Self, ProblemKind> {
        let svg = std::str::from_utf8(file).map_err(|_| ProblemKind::NotUtf8)?;
        // Only tells apart a file that is something else: whatever shows it
        // parses it.
        if !svg.contains("<svg") {
            return Err(ProblemKind::NotAnSvg);
        }
        Ok(Icon(svg.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
