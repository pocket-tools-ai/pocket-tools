//! Nothing of the person or their tools is sent.

use std::{
    collections::{BTreeMap, HashMap},
    fmt::Display,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures::{StreamExt, TryStreamExt, stream};
use reqwest::{Client, StatusCode, Url, header};
use serde::Deserialize;
use tool_editor::MAX_DRAFT_BYTES;

/// Larger files are libraries: copied, never read.
const MAX_READABLE_BYTES: usize = 100 * 1024;
/// Of a folder with more, only what is directly in it is listed.
const MAX_LISTED_WHOLE: usize = 200;
const MAX_LISTED: usize = 500;
const DOWNLOADS_AT_ONCE: usize = 8;
/// With nothing coming in, not in all: on a slow phone a library takes minutes.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);
/// What stands for a file kept in Git LFS.
const LFS_POINTER_START: &[u8] = b"version https://git-lfs.github.com/spec/";

#[derive(thiserror::Error, Debug)]
pub enum RepositoryError {
    #[error("\"{0}\" is not a repository on GitHub: write it as owner/name")]
    NotARepository(String),
    #[error("GitHub has no public repository {0}: check its owner and name, or it is private")]
    NoSuchRepository(Repository),
    #[error("GitHub has no {0}: the repository has no such tag, branch or commit")]
    NothingAt(Repository),
    #[error("GitHub can't be reached now: {0}")]
    NotReached(String),
    #[error("GitHub answers no more questions from here for now: try again in an hour")]
    AskedTooMuch,
    #[error("{0} has more files than can be listed")]
    TooManyFiles(Repository),
    #[error("{repository} has no {path}: list_repository_files says what there is")]
    NoSuchFile {
        repository: Repository,
        path: String,
    },
    #[error("those files weigh {0} bytes together, more than a tool may: name fewer in `paths`")]
    TooHeavy(usize),
    #[error("{0} is too large to read, but it can be copied")]
    TooLargeToRead(String),
    #[error("{0} is not text")]
    NotText(String),
    #[error("{0} is kept in Git LFS, which can't be read or copied from: leave it out")]
    KeptInLfs(String),
}

impl From<reqwest::Error> for RepositoryError {
    fn from(error: reqwest::Error) -> Self {
        RepositoryError::NotReached(error.without_url().to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Repository {
    owner: String,
    name: String,
    /// A tag, a branch or a commit; without one, its default branch.
    at: Option<String>,
}

impl Display for Repository {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)?;
        match &self.at {
            Some(at) => write!(formatter, "@{at}"),
            None => Ok(()),
        }
    }
}

impl Repository {
    fn parse(text: &str) -> Result<Self, RepositoryError> {
        let short = text.trim().trim_end_matches('/');
        let short = short.strip_prefix("https://github.com/").unwrap_or(short);
        let (short, at) = match short.split_once('@') {
            Some((short, at)) => (short, Some(at)),
            None => (short, None),
        };
        let short = short.strip_suffix(".git").unwrap_or(short);
        let is_plain = |part: &str| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        match short.split_once('/') {
            Some((owner, name))
                if is_plain(owner) && is_plain(name) && at.is_none_or(is_plain) =>
            {
                Ok(Repository {
                    owner: owner.to_string(),
                    name: name.to_string(),
                    at: at.map(str::to_string),
                })
            }
            _ => Err(RepositoryError::NotARepository(text.to_string())),
        }
    }
}

/// At one commit, so that what is read and copied goes together whatever is pushed meanwhile.
struct Snapshot {
    repository: Repository,
    commit: String,
    bytes_by_path: BTreeMap<String, usize>,
}

impl Snapshot {
    /// By their path inside it.
    fn files_in(&self, folder: &str) -> Result<BTreeMap<&str, usize>, RepositoryError> {
        let folder = folder.trim_matches('/');
        let files: BTreeMap<&str, usize> = self
            .bytes_by_path
            .iter()
            .filter_map(|(path, bytes)| Some((inside_folder(folder, path)?, *bytes)))
            .collect();
        if files.is_empty() {
            return Err(self.has_no(folder));
        }
        Ok(files)
    }

    fn has_no(&self, path: &str) -> RepositoryError {
        RepositoryError::NoSuchFile {
            repository: self.repository.clone(),
            path: path.to_string(),
        }
    }
}

fn inside_folder<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(path);
    }
    path.strip_prefix(folder)?.strip_prefix('/')
}

pub fn join_folder(folder: &str, path: &str) -> String {
    match folder.trim_matches('/') {
        "" => path.to_string(),
        folder => format!("{folder}/{path}"),
    }
}

fn listing(files: &BTreeMap<&str, usize>) -> String {
    if files.len() <= MAX_LISTED_WHOLE {
        let lines = files
            .iter()
            .map(|(path, bytes)| format!("- {path} ({bytes} bytes)"));
        return lines.collect::<Vec<_>>().join("\n");
    }
    let mut lines = Vec::new();
    let mut files_by_folder: BTreeMap<&str, usize> = BTreeMap::new();
    for (path, bytes) in files {
        match path.split_once('/') {
            Some((folder, _)) => *files_by_folder.entry(folder).or_default() += 1,
            None => lines.push(format!("- {path} ({bytes} bytes)")),
        }
    }
    let folders = files_by_folder.iter();
    lines.extend(folders.map(|(folder, count)| format!("- {folder}/ ({count} files)")));
    let more = lines.len().saturating_sub(MAX_LISTED);
    lines.truncate(MAX_LISTED);
    if more > 0 {
        lines.push(format!("(… {more} more)"));
    }
    lines.push("Name one of its folders in `folder` to see what is in it.".to_string());
    lines.join("\n")
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<TreeEntry>,
    truncated: bool,
}

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    mode: String,
    size: Option<usize>,
}

impl TreeEntry {
    /// Not a folder, a link or another repository.
    fn is_plain_file(&self) -> bool {
        self.mode.starts_with("100")
    }
}

pub struct GithubRepositories {
    client: Client,
    api: Url,
    contents: Url,
    seen: Mutex<HashMap<Repository, Arc<Snapshot>>>,
}

impl Default for GithubRepositories {
    fn default() -> Self {
        let url = |url| Url::parse(url).expect("a URL");
        GithubRepositories::at(
            url("https://api.github.com"),
            url("https://raw.githubusercontent.com"),
        )
    }
}

/// GitHub answers a few dozen questions an hour from the same place.
fn has_asked_too_much(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    )
}

fn at_path<'a>(base: &Url, segments: impl IntoIterator<Item = &'a str>) -> Url {
    let mut url = base.clone();
    url.path_segments_mut()
        .expect("an http address")
        .pop_if_empty()
        .extend(segments);
    url
}

impl GithubRepositories {
    fn at(api: Url, contents: Url) -> Self {
        let client = Client::builder()
            // The system's certificates are out of OpenSSL's reach on Android.
            .use_rustls_tls()
            .connect_timeout(SILENCE_LIMIT)
            .read_timeout(SILENCE_LIMIT)
            // GitHub refuses whoever does not say what they are.
            .user_agent("coding-agent")
            .build()
            .expect("plain settings");
        GithubRepositories {
            client,
            api,
            contents,
            seen: Mutex::default(),
        }
    }

    /// Only listing it whole looks for a newer commit.
    pub async fn list(
        &self,
        repository: &str,
        folder: Option<&str>,
    ) -> Result<String, RepositoryError> {
        let repository = Repository::parse(repository)?;
        let snapshot = match folder {
            Some(_) => self.snapshot(&repository).await?,
            None => self.newest_snapshot(&repository).await?,
        };
        Ok(listing(&snapshot.files_in(folder.unwrap_or_default())?))
    }

    pub async fn read(&self, repository: &str, path: &str) -> Result<String, RepositoryError> {
        let snapshot = self.snapshot(&Repository::parse(repository)?).await?;
        let bytes = snapshot.bytes_by_path.get(path);
        if *bytes.ok_or_else(|| snapshot.has_no(path))? > MAX_READABLE_BYTES {
            return Err(RepositoryError::TooLargeToRead(path.to_string()));
        }
        let contents = self.download(&snapshot, path).await?;
        String::from_utf8(contents).map_err(|_| RepositoryError::NotText(path.to_string()))
    }

    /// By their path inside the folder; each of `paths` is a file or a folder in it.
    pub async fn files(
        &self,
        repository: &str,
        folder: &str,
        paths: Option<&[String]>,
    ) -> Result<BTreeMap<String, Vec<u8>>, RepositoryError> {
        let snapshot = self.snapshot(&Repository::parse(repository)?).await?;
        let mut files = snapshot.files_in(folder)?;
        if let Some(paths) = paths {
            let is_at = |file: &str, path: &str| {
                let path = path.trim_end_matches('/');
                !path.is_empty() && (file == path || inside_folder(path, file).is_some())
            };
            let missing = paths
                .iter()
                .find(|path| !files.keys().any(|file| is_at(file, path)));
            if let Some(missing) = missing {
                return Err(snapshot.has_no(&join_folder(folder, missing)));
            }
            files.retain(|file, _| paths.iter().any(|path| is_at(file, path)));
        }
        let bytes: usize = files.values().sum();
        if bytes > MAX_DRAFT_BYTES {
            return Err(RepositoryError::TooHeavy(bytes));
        }
        let downloads = files.into_keys().map(str::to_owned).map(|path| {
            let snapshot = &snapshot;
            async move {
                let contents = self.download(snapshot, &join_folder(folder, &path)).await?;
                Ok::<_, RepositoryError>((path, contents))
            }
        });
        stream::iter(downloads)
            .buffer_unordered(DOWNLOADS_AT_ONCE)
            .try_collect()
            .await
    }

    /// As it was when last listed whole.
    async fn snapshot(&self, repository: &Repository) -> Result<Arc<Snapshot>, RepositoryError> {
        let seen = self.seen.lock().unwrap().get(repository).cloned();
        match seen {
            Some(snapshot) => Ok(snapshot),
            None => self.fetch_snapshot(repository).await,
        }
    }

    /// As it was, while GitHub doesn't say how it is now.
    async fn newest_snapshot(
        &self,
        repository: &Repository,
    ) -> Result<Arc<Snapshot>, RepositoryError> {
        match self.fetch_snapshot(repository).await {
            Err(RepositoryError::AskedTooMuch | RepositoryError::NotReached(_)) => {
                self.snapshot(repository).await
            }
            looked => looked,
        }
    }

    async fn fetch_snapshot(
        &self,
        repository: &Repository,
    ) -> Result<Arc<Snapshot>, RepositoryError> {
        let Repository { owner, name, at } = repository;
        let at = at.as_deref().unwrap_or("HEAD");
        let commit = at_path(&self.api, ["repos", owner, name, "commits", at]);
        let asking = self
            .client
            .get(commit)
            .header(header::ACCEPT, "application/vnd.github.sha");
        let answered = asking.send().await?;
        if has_asked_too_much(answered.status()) {
            return Err(RepositoryError::AskedTooMuch);
        }
        if answered.status() == StatusCode::NOT_FOUND {
            return Err(RepositoryError::NoSuchRepository(repository.clone()));
        }
        // What GitHub answers for a tag, branch or commit it doesn't have.
        if answered.status() == StatusCode::UNPROCESSABLE_ENTITY {
            return Err(RepositoryError::NothingAt(repository.clone()));
        }
        let commit = answered.error_for_status()?.text().await?;
        let mut tree = at_path(&self.api, ["repos", owner, name, "git", "trees", &commit]);
        tree.set_query(Some("recursive=1"));
        let answered = self.client.get(tree).send().await?;
        if has_asked_too_much(answered.status()) {
            return Err(RepositoryError::AskedTooMuch);
        }
        let answered = answered.error_for_status()?;
        let Tree { tree, truncated } = answered.json().await?;
        if truncated {
            return Err(RepositoryError::TooManyFiles(repository.clone()));
        }
        let snapshot = Arc::new(Snapshot {
            repository: repository.clone(),
            commit,
            bytes_by_path: tree
                .into_iter()
                .filter(TreeEntry::is_plain_file)
                .map(|file| (file.path, file.size.unwrap_or_default()))
                .collect(),
        });
        let mut seen = self.seen.lock().unwrap();
        seen.insert(repository.clone(), snapshot.clone());
        Ok(snapshot)
    }

    async fn download(&self, snapshot: &Snapshot, path: &str) -> Result<Vec<u8>, RepositoryError> {
        let Repository { owner, name, .. } = &snapshot.repository;
        let segments = [owner.as_str(), name, &snapshot.commit]
            .into_iter()
            .chain(path.split('/'));
        let asking = self.client.get(at_path(&self.contents, segments));
        let answered = asking.send().await?.error_for_status()?;
        let contents = answered.bytes().await?;
        if contents.starts_with(LFS_POINTER_START) {
            return Err(RepositoryError::KeptInLfs(path.to_string()));
        }
        Ok(contents.to_vec())
    }
}

#[cfg(test)]
mod tests;
