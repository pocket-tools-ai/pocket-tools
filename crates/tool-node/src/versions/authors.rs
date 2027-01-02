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
use tool::{Author, BlobHash, OpHash};
use tool_store::{MAX_NAME_CHARS, Profile, StoreError, ToolStore, VersionOp};

use super::{VersionRefusal, VersionsTopic};
use crate::{
    ToolNodeError,
    blobs::blob_hash,
    open_topic::{CouldWrite, PublicGroup, import_one, sign_group_creation},
    p2panda_ids::{author, verifying_key},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AuthorInfo {
    pub author: Author,
    /// None if they have not said.
    pub name: Option<String>,
    /// None also until it arrives.
    pub avatar: Option<BlobHash>,
    pub is_me: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AuthorRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    /// As they say: nobody checks that it is them.
    pub name: String,
    /// None also until it arrives.
    pub avatar: Option<BlobHash>,
}

/// What the person goes by, to say it to the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MyProfile {
    pub name: String,
    pub avatar_jpeg: Option<Vec<u8>>,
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

    pub async fn list_authors(&self) -> Result<Vec<AuthorInfo>, StoreError> {
        let mut profiles = self.store.versions.profiles()?;
        let mut authors = Vec::new();
        for author in self.store.versions.tool_authors()? {
            let profile = profiles.remove(&author);
            let avatar = profile.as_ref().and_then(|profile| profile.avatar);
            authors.push(AuthorInfo {
                author,
                name: profile.map(|profile| profile.name),
                avatar: self.once_arrived(avatar).await,
                is_me: author == self.me,
            });
        }
        Ok(authors)
    }

    /// Their pictures too, if they have one.
    pub(super) async fn is_known_who_all_authors_are(&self) -> Result<bool, StoreError> {
        let profiles = self.store.versions.profiles()?;
        for author in self.store.versions.tool_authors()? {
            let Some(profile) = profiles.get(&author) else {
                return Ok(false);
            };
            if profile.avatar != self.once_arrived(profile.avatar).await {
                return Ok(false);
            }
        }
        Ok(true)
    }

    async fn once_arrived(&self, avatar: Option<BlobHash>) -> Option<BlobHash> {
        let avatar = avatar?;
        self.blobs.has(avatar).await.then_some(avatar)
    }

    /// Those no author has answered yet.
    pub async fn list_author_requests(&self) -> Result<Vec<AuthorRequestInfo>, StoreError> {
        let authors = self.store.versions.tool_authors()?;
        let mut requests = self.store.versions.author_requests()?;
        requests.retain(|request| !request.is_declined && !authors.contains(&request.author));
        let mut waiting = Vec::new();
        for request in requests {
            waiting.push(AuthorRequestInfo {
                hash: request.hash,
                timestamp: request.timestamp,
                name: request.profile.name,
                avatar: self.once_arrived(request.profile.avatar).await,
            });
        }
        Ok(waiting)
    }

    pub fn is_waiting_to_be_author(&self) -> Result<bool, StoreError> {
        let requests = self.store.versions.author_requests()?;
        let mine = requests
            .iter()
            .any(|request| request.author == self.me && !request.is_declined);
        Ok(mine && !self.is_author()?)
    }

    pub async fn ask_to_be_author(&self, me: MyProfile) -> Result<(), ToolNodeError> {
        if self.is_author()? {
            return Err(VersionRefusal::IsAnAuthorAlready.into());
        }
        if self.is_waiting_to_be_author()? {
            return Ok(());
        }
        self.publish_profile(me, VersionOp::AskToBeAuthor).await
    }

    /// Nothing is written if it is what they said last, or they have no name.
    pub async fn say_who_i_am(&self, me: MyProfile) -> Result<(), ToolNodeError> {
        if me.name.trim().is_empty() {
            return Ok(());
        }
        self.publish_profile(me, VersionOp::AuthorProfile).await
    }

    async fn publish_profile(
        &self,
        me: MyProfile,
        op_with: fn(Profile) -> VersionOp,
    ) -> Result<(), ToolNodeError> {
        let name = check_name(me.name)?;
        // Kept until an operation names it.
        let kept = match me.avatar_jpeg {
            Some(jpeg) => Some(self.blobs.put(jpeg).await.map_err(ToolNodeError::blobs)?),
            None => None,
        };
        let avatar = kept.as_ref().map(|kept| blob_hash(kept.hash()));
        if avatar.is_some() {
            self.blobs
                .flush_to_disk()
                .await
                .map_err(ToolNodeError::blobs)?;
        }
        let op = op_with(Profile { name, avatar });
        let said = self.store.versions.profiles()?.remove(&self.me);
        if matches!(&op, VersionOp::AuthorProfile(profile) if said.as_ref() == Some(profile)) {
            return Ok(());
        }
        self.publish(op).await?;
        Ok(())
    }

    /// `me` is whoever accepts, for the one who asked to know who the other authors
    /// are.
    pub async fn accept_author(&self, request: OpHash, me: MyProfile) -> Result<(), ToolNodeError> {
        let _changing = self.changing_authors.lock().await;
        let asked = self.author_to_answer(request)?;
        let key = verifying_key(&asked).ok_or(ToolNodeError::NobodysKey(asked))?;
        let group = match self.authors.group().await? {
            Some(group) => group,
            None => self.start_authors_group().await?,
        };
        self.say_who_i_am(me).await?;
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
