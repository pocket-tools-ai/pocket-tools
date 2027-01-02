//! Kept apart from the node, so it can be shown once the node closes.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use iroh_blobs::Hash;
use serde::Serialize;
use tool::{Author, BundleHash, OpHash, is_written_only_by_the_app};
use tool_store::{ChangeRequest, RequestState, StoreError, Version, VersionOp};

use super::{AuthorInfo, AuthorRequestInfo, VersionsTopic};
use crate::Blobs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownVersions {
    /// Oldest first.
    pub versions: Vec<Version>,
    me: Author,
    /// Newest of those this device has or moves to: of two published at once, the
    /// other waits.
    current: Option<Version>,
    pub authors: Vec<AuthorInfo>,
    /// Who else asks to be one. Nobody but the authors is told.
    pub author_requests: Vec<AuthorRequestInfo>,
    pub is_waiting_to_be_author: bool,
    /// Another version its authors have to put into one with this device's.
    pub has_versions_to_merge: bool,
    /// Oldest first.
    change_requests: Vec<ChangeRequest>,
    /// Nothing reads them: they make this differ from before when a bundle
    /// arrives, which is how whoever shows it is told that a request's files can
    /// be shown.
    arrived_bundles: HashSet<BundleHash>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    /// A few words that name it, from whoever asks: empty when they could not
    /// tell.
    pub title: String,
    /// What whoever asks says it does: empty when they could not tell.
    pub summary: String,
    pub state: RequestState,
    pub changes_rules: bool,
    /// The author has published other versions since it was made.
    pub is_behind_main: bool,
    /// Nothing until its bundle and the one it changes have arrived.
    pub changed_files: Option<Vec<String>>,
}

impl VersionsTopic {
    pub async fn known_versions(&self) -> Result<KnownVersions, StoreError> {
        let change_requests = self.list_change_requests()?;
        let mut arrived_bundles = HashSet::new();
        for request in &change_requests {
            for bundle in [request.version.bundle, request.merge_base.bundle] {
                if self.blobs.bundle_files(bundle).await.is_some() {
                    arrived_bundles.insert(bundle);
                }
            }
        }
        Ok(KnownVersions {
            versions: self.list_versions()?,
            me: self.me,
            current: self.current_version()?,
            author_requests: if self.is_author()? {
                self.list_author_requests().await?
            } else {
                Vec::new()
            },
            authors: self.list_authors().await?,
            is_waiting_to_be_author: self.is_waiting_to_be_author()?,
            has_versions_to_merge: self.is_author()? && self.version_to_merge()?.is_some(),
            change_requests,
            arrived_bundles,
        })
    }
}

/// What happened to a request, to change the tool or to be its author, between two
/// reads of what is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestNews {
    /// One this device asked for went from waiting to accepted or declined.
    MineAnswered {
        hash: OpHash,
        title: String,
        state: RequestState,
    },
    /// Someone asked the author for a change.
    ArrivedToAnswer { hash: OpHash, title: String },
    /// Someone asked the authors to be one of them.
    WantsToBeAuthor { hash: OpHash, name: String },
}

impl RequestNews {
    pub fn request(&self) -> OpHash {
        match self {
            RequestNews::MineAnswered { hash, .. }
            | RequestNews::ArrivedToAnswer { hash, .. }
            | RequestNews::WantsToBeAuthor { hash, .. } => *hash,
        }
    }
}

impl VersionsTopic {
    /// None for a request that this device need not answer, or no longer.
    pub(crate) async fn request_news_in(
        &self,
        hash: OpHash,
        op: VersionOp,
    ) -> Result<Option<RequestNews>, StoreError> {
        let requests = self.list_change_requests()?;
        let mine = |state: RequestState, is_it: &dyn Fn(&ChangeRequest) -> bool| {
            let mut mine = requests.iter().filter(|asked| asked.author == self.me);
            let answered = mine.find(|asked| asked.state == state && is_it(asked))?;
            Some(RequestNews::MineAnswered {
                hash: answered.hash,
                title: answered.title.clone(),
                state,
            })
        };
        Ok(match op {
            VersionOp::AskToBeAuthor(_) if self.is_author()? => {
                let waiting = self.list_author_requests().await?;
                let asked = waiting.into_iter().find(|asked| asked.hash == hash);
                asked.map(
                    |AuthorRequestInfo { name, .. }| RequestNews::WantsToBeAuthor { hash, name },
                )
            }
            VersionOp::ChangeRequest { title, .. } if self.is_author()? => requests
                .iter()
                .any(|asked| asked.hash == hash && asked.state == RequestState::Waiting)
                .then_some(RequestNews::ArrivedToAnswer { hash, title }),
            VersionOp::Decline { change_request, .. } => mine(RequestState::Declined, &|asked| {
                asked.hash == change_request
            }),
            // Accepted by publishing a version made from it.
            VersionOp::SetBranchHead { version, .. } => {
                let published = self.list_versions()?;
                let parents = published
                    .into_iter()
                    .find(|one| one.hash() == version)
                    .map_or_else(Vec::new, |published| published.parents);
                mine(RequestState::Accepted, &|asked| {
                    let asked = asked.version.hash();
                    asked == version || parents.contains(&asked)
                })
            }
            _ => None,
        })
    }
}

impl KnownVersions {
    pub fn is_author(&self) -> bool {
        self.authors.iter().any(|author| author.is_me)
    }

    /// Whether what others write about the tool's versions may be for this person: what
    /// is asked of an author, or the answer to what they asked.
    pub fn may_bring_news(&self) -> bool {
        let mut requests = self.change_requests.iter();
        self.is_author()
            || requests.any(|asked| asked.author == self.me && asked.state == RequestState::Waiting)
    }

    pub fn has_same_authors(&self, other: &KnownVersions) -> bool {
        let keys = |known: &KnownVersions| -> Vec<Author> {
            known.authors.iter().map(|author| author.author).collect()
        };
        keys(self) == keys(other)
    }

    pub fn request_news_since(&self, before: &KnownVersions) -> Vec<RequestNews> {
        let mut news = Vec::new();
        for request in &self.change_requests {
            let state_before = before.change_request(request.hash).map(|it| it.state);
            let is_answered = matches!(
                request.state,
                RequestState::Accepted | RequestState::Declined
            );
            let (hash, title) = (request.hash, request.title.clone());
            if request.author == self.me {
                if is_answered && state_before == Some(RequestState::Waiting) {
                    let state = request.state;
                    news.push(RequestNews::MineAnswered { hash, title, state });
                }
            } else if self.is_author()
                && request.state == RequestState::Waiting
                && state_before.is_none()
            {
                news.push(RequestNews::ArrivedToAnswer { hash, title });
            }
        }
        let known_before = |hash: OpHash| {
            let mut before = before.author_requests.iter();
            before.any(|request| request.hash == hash)
        };
        for AuthorRequestInfo { hash, name, .. } in &self.author_requests {
            if !known_before(*hash) {
                let (hash, name) = (*hash, name.clone());
                news.push(RequestNews::WantsToBeAuthor { hash, name });
            }
        }
        news
    }

    pub fn change_request(&self, hash: OpHash) -> Option<&ChangeRequest> {
        self.change_requests
            .iter()
            .find(|request| request.hash == hash)
    }

    pub async fn change_requests_to_answer(&self, blobs: &Blobs) -> Vec<ChangeRequestInfo> {
        let mut to_answer = Vec::new();
        if !self.is_author() {
            return to_answer;
        }
        let newest_first = self.change_requests.iter().rev();
        for request in newest_first.filter(|request| request.state == RequestState::Waiting) {
            to_answer.push(self.info(request, blobs).await);
        }
        to_answer
    }

    /// Newest first. One withdrawn was replaced, or taken back: it is not shown.
    pub async fn my_change_requests(&self, blobs: &Blobs) -> Vec<ChangeRequestInfo> {
        let mut mine = Vec::new();
        let newest_first = self.change_requests.iter().rev();
        for request in newest_first
            .filter(|request| request.author == self.me && request.state != RequestState::Withdrawn)
        {
            mine.push(self.info(request, blobs).await);
        }
        mine
    }

    async fn info(&self, request: &ChangeRequest, blobs: &Blobs) -> ChangeRequestInfo {
        let ChangeRequest {
            merge_base,
            version: requested,
            ..
        } = request;
        let newest = self.current.as_ref();
        ChangeRequestInfo {
            hash: request.hash,
            timestamp: request.timestamp,
            title: request.title.clone(),
            summary: request.summary.clone(),
            state: request.state,
            changes_rules: merge_base.rules != requested.rules,
            is_behind_main: newest.is_some_and(|newest| newest != merge_base),
            changed_files: changed_files(blobs, merge_base.bundle, requested.bundle).await,
        }
    }
}

async fn changed_files(
    blobs: &Blobs,
    before: BundleHash,
    after: BundleHash,
) -> Option<Vec<String>> {
    let files = async |bundle| -> Option<BTreeMap<String, Hash>> {
        let collection = blobs.bundle_files(bundle).await?;
        Some(collection.iter().cloned().collect())
    };
    let (before, after) = (files(before).await?, files(after).await?);
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let changed = paths
        .into_iter()
        .filter(|path| !is_written_only_by_the_app(path))
        .filter(|path| before.get(*path) != after.get(*path));
    Some(changed.cloned().collect())
}
