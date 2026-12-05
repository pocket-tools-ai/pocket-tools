use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::filesystem::FileSystem;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_blob_hash: Option<String>,
}

pub fn read(files: &FileSystem) -> io::Result<Option<Profile>> {
    match fs::read(files.profile_path()) {
        Ok(json) => Ok(Some(serde_json::from_slice(&json)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn write(files: &FileSystem, profile: &Profile) -> io::Result<()> {
    fs::write(files.profile_path(), serde_json::to_vec(profile)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_no_profile_before_the_first_launch() {
        let (_folder, files) = FileSystem::temporary();
        assert_eq!(read(&files).unwrap(), None);
    }

    #[test]
    fn a_saved_profile_is_read_back() {
        let (_folder, files) = FileSystem::temporary();
        let profile = Profile {
            name: "Marta".to_string(),
            avatar_blob_hash: None,
        };
        write(&files, &profile).unwrap();
        assert_eq!(read(&files).unwrap(), Some(profile));
    }
}
