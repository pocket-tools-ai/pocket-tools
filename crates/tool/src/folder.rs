use std::{collections::BTreeMap, fs, path::Path};

use crate::{ToolError, ToolFiles};

impl ToolFiles {
    pub fn from_dir(dir: &Path) -> Result<Self, ToolError> {
        let mut files = BTreeMap::new();
        collect_dir_files(dir, dir, &mut files)?;
        Self::from_files(files)
    }

    pub fn write_to_dir(&self, dir: &Path) -> Result<(), ToolError> {
        for (path, contents) in self.files() {
            let target = dir.join(path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, contents)?;
        }
        Ok(())
    }
}

fn collect_dir_files(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ToolError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_dir_files(root, &path, files)?;
            continue;
        }
        let relative = path.strip_prefix(root).expect("walked from root");
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        files.insert(parts.join("/"), fs::read(&path)?);
    }
    Ok(())
}
