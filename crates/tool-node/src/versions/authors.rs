//! Who publishes the tool's versions. Whoever made it is its only author until they
//! let someone else be: then they start a public group, in the versions topic itself,
//! and its members are the authors, all alike.
//!
//! What only an author does says what they had seen of that group, so every device
//! agrees on whether they were one.

use std::sync::{Arc, Mutex};

use p2panda::{Hash, spaces::AccessLevel, streams::StreamPublisher};
use p2panda_store::SqliteStore;
use serde::Serialize;
use tool::{Author, OpHash};
use tool_store::{MAX_NAME_CHARS, StoreError, ToolStore, VersionOp};

use super::{VersionRefusal, VersionsTopic};
use crate::{
    ToolNodeError,
    open_topic::{CouldWrite, PublicGroup, import_one, sign_group_creation},
    p2panda_ids::{author, verifying_key},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AuthorInfo {
    pub author: Author,
    /// None if they have not said.
    pub name: Option<String>,
    pub is_me: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AuthorRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    /// As they say: nobody checks that it is them.
    pub name: String,
}

pub(super) struct AuthorsGroup {
    p2panda: Arc<p2panda::Node>,
    signed_logs: SqliteStore,
    store: ToolStore,
    importer: StreamPublisher<VersionOp>,
    found: Mutex<Option<Arc<PublicGroup<VersionOp>>>>,
}

impl AuthorsGroup {
    pub(super) fn new(
        p2panda: &Arc<p2panda::Node>,
        signed_logs: &SqliteStore,
        store: &ToolStore,
        importer: &StreamPublisher<VersionOp>,
    ) -> Self {
        AuthorsGroup {
            p2panda: p2panda.clone(),
            signed_logs: signed_logs.clone(),
            store: store.clone(),
            importer: importer.clone(),
            found: Mutex::default(),
        }
    }

    fn already_found(&self) -> Option<Arc<PublicGroup<VersionOp>>> {
        self.found
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// None while whoever made the tool is its only author, or what started the
    /// group is still on its way.
    async fn group(&self) -> Result<Option<Arc<PublicGroup<VersionOp>>>, ToolNodeError> {
        if let Some(found) = self.already_found() {
            return Ok(Some(found));
        }
        let Some(creation) = self.store.versions.authors_group()? else {
            return Ok(None);
        };
        let creation = Hash::from(*creation.as_bytes());
        let found =
            PublicGroup::find(&self.p2panda, &self.signed_logs, creation, &self.importer).await?;
        let found = found.map(Arc::new);
        *self
            .found
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = found.clone();
        Ok(found)
    }

    /// So that the store knows them, also once the node closes.
    pub(super) async fn save_authors(&self) -> Result<(), ToolNodeError> {
        let Some(group) = self.group().await? else {
            return Ok(());
        };
        let members = group.members().await?;
        let authors: Vec<Author> = members
            .iter()
            .filter(|(_, level)| *level == AccessLevel::Manage)
            .map(|(member, _)| author(member))
            .collect();
        if !authors.is_empty() {
            self.store.set_tool_authors(&authors)?;
        }
        Ok(())
    }

    pub(super) async fn seen_changes(&self) -> Result<Vec<OpHash>, ToolNodeError> {
        let Some(group) = self.group().await? else {
            return Ok(Vec::new());
        };
        let newest = group.newest_changes().await?;
        Ok(newest
            .iter()
            .map(|change| OpHash::from(*change.as_bytes()))
            .collect())
    }

    /// Whoever made the tool was its author before there was any group.
    pub(super) async fn was_author(
        &self,
        author: &Author,
        seen_changes: &[OpHash],
    ) -> Result<CouldWrite, ToolNodeError> {
        let is_its_maker = *author == self.store.tool().genesis().author;
        if seen_changes.is_empty() {
            return Ok(if is_its_maker {
                CouldWrite::Yes
            } else {
                CouldWrite::No
            });
        }
        let Some(key) = verifying_key(author) else {
            return Ok(CouldWrite::No);
        };
        let Some(group) = self.group().await? else {
            return Ok(CouldWrite::NotKnownYet);
        };
        let seen: Vec<Hash> = seen_changes
            .iter()
            .map(|change| Hash::from(*change.as_bytes()))
            .collect();
        group.could_write(key, &seen).await
    }
}

impl VersionsTopic {
    pub fn is_author(&self) -> Result<bool, StoreError> {
        Ok(self.store.versions.tool_authors()?.contains(&self.me))
    }

    pub(super) fn require_author(&self, refusal: VersionRefusal) -> Result<(), ToolNodeError> {
        if self.is_author()? {
            Ok(())
        } else {
            Err(refusal.into())
        }
    }

    pub fn list_authors(&self) -> Result<Vec<AuthorInfo>, StoreError> {
        let names = self.store.versions.names()?;
        let authors = self.store.versions.tool_authors()?;
        Ok(authors
            .into_iter()
            .map(|author| AuthorInfo {
                author,
                name: names.get(&author).cloned(),
                is_me: author == self.me,
            })
            .collect())
    }

    /// Those no author has answered yet.
    pub fn list_author_requests(&self) -> Result<Vec<AuthorRequestInfo>, StoreError> {
        let authors = self.store.versions.tool_authors()?;
        let mut requests = self.store.versions.author_requests()?;
        requests.retain(|request| !request.is_declined && !authors.contains(&request.author));
        Ok(requests
            .into_iter()
            .map(|request| AuthorRequestInfo {
                hash: request.hash,
                timestamp: request.timestamp,
                name: request.name,
            })
            .collect())
    }

    pub fn is_waiting_to_be_author(&self) -> Result<bool, StoreError> {
        let requests = self.store.versions.author_requests()?;
        let mine = requests
            .iter()
            .any(|request| request.author == self.me && !request.is_declined);
        Ok(mine && !self.is_author()?)
    }

    pub async fn ask_to_be_author(&self, name: String) -> Result<(), ToolNodeError> {
        if self.is_author()? {
            return Err(VersionRefusal::IsAnAuthorAlready.into());
        }
        if self.is_waiting_to_be_author()? {
            return Ok(());
        }
        let name = check_name(name)?;
        self.publish(VersionOp::AskToBeAuthor { name }).await?;
        Ok(())
    }

    /// `my_name` is what whoever accepts goes by, for the one who asked to know who
    /// the other authors are.
    pub async fn accept_author(
        &self,
        request: OpHash,
        my_name: String,
    ) -> Result<(), ToolNodeError> {
        let _changing = self.changing_authors.lock().await;
        let asked = self.author_to_answer(request)?;
        let key = verifying_key(&asked).ok_or(ToolNodeError::NobodysKey(asked))?;
        let group = match self.authors.group().await? {
            Some(group) => group,
            None => self.start_authors_group().await?,
        };
        if self.store.versions.names()?.get(&self.me) != Some(&my_name) && !my_name.is_empty() {
            let name = check_name(my_name)?;
            self.publish(VersionOp::AuthorName { name }).await?;
        }
        Box::pin(group.add(key, AccessLevel::Manage)).await?;
        self.authors.save_authors().await
    }

    pub async fn decline_author(&self, request: OpHash) -> Result<(), ToolNodeError> {
        self.author_to_answer(request)?;
        let seen_author_changes = self.authors.seen_changes().await?;
        self.publish(VersionOp::DeclineAuthor {
            request,
            seen_author_changes,
        })
        .await?;
        Ok(())
    }

    /// Any author, or oneself: only the last one has to stay.
    pub async fn remove_author(&self, author: Author) -> Result<(), ToolNodeError> {
        let _changing = self.changing_authors.lock().await;
        self.require_author(VersionRefusal::OnlyAuthorsChooseAuthors)?;
        let authors = self.store.versions.tool_authors()?;
        if !authors.contains(&author) {
            return Err(VersionRefusal::IsNotAnAuthor.into());
        }
        let group = match self.authors.group().await? {
            Some(group) if authors.len() > 1 => group,
            _ => return Err(VersionRefusal::TheLastAuthorStays.into()),
        };
        let key = verifying_key(&author).ok_or(ToolNodeError::NobodysKey(author))?;
        Box::pin(group.remove(key)).await?;
        self.authors.save_authors().await
    }

    fn author_to_answer(&self, request: OpHash) -> Result<Author, ToolNodeError> {
        self.require_author(VersionRefusal::OnlyAuthorsChooseAuthors)?;
        let authors = self.store.versions.tool_authors()?;
        let requests = self.store.versions.author_requests()?;
        let asked = requests
            .into_iter()
            .find(|asked| asked.hash == request && !asked.is_declined)
            .map(|asked| asked.author)
            .filter(|author| !authors.contains(author));
        Ok(asked.ok_or(VersionRefusal::NotWaitingForAnAnswer)?)
    }

    /// Imported before anything names it: stopped halfway, there is only a group
    /// that nobody hears of.
    async fn start_authors_group(&self) -> Result<Arc<PublicGroup<VersionOp>>, ToolNodeError> {
        let signed = sign_group_creation(&self.p2panda).await?;
        let creation = OpHash::from(*signed.hash.as_bytes());
        import_one(&self.importer, signed).await?;
        self.publish(VersionOp::StartAuthorsGroup { creation })
            .await?;
        let started = self.authors.group().await?;
        started.ok_or(ToolNodeError::NotKept)
    }
}

fn check_name(name: String) -> Result<String, VersionRefusal> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(VersionRefusal::NoName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(VersionRefusal::NameTooLong);
    }
    Ok(name)
}
