//! What a tool's node gives Dash Chat's mailboxes: the operations it carries,
//! how logs are named on the mailbox, and where it reads them from.

use std::{collections::BTreeMap, fmt, str::FromStr};

use futures::TryStreamExt;
use mailbox_client::{MailboxItem, MailboxKey, SeqNum, store::MailboxStore};
use p2panda::{
    Hash, Topic, VerifyingKey,
    operation::{Header, LogId, Operation},
};
use p2panda_core::Body;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An operation as it travels through a mailbox. The topic only appears hashed
/// in the header, so it travels beside it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MailboxOperation {
    pub topic: Topic,
    #[serde(with = "header_bytes")]
    pub header: Header,
    pub body: Option<Body>,
}

impl MailboxItem for MailboxOperation {
    type Hash = Hash;
    type Log = AuthorLog;
    type Topic = Topic;

    fn seq_num(&self) -> SeqNum {
        self.header.seq_num
    }

    fn hash(&self) -> Hash {
        self.header.hash()
    }

    fn log(&self) -> AuthorLog {
        AuthorLog {
            author: self.header.verifying_key,
            log_id: self.header.extensions.log_id(),
        }
    }

    fn topic(&self) -> Topic {
        self.topic
    }
}

impl From<MailboxOperation> for Operation {
    fn from(operation: MailboxOperation) -> Self {
        Operation {
            hash: operation.header.hash(),
            header: operation.header,
            body: operation.body,
        }
    }
}

/// One author's log, written `<author>.<log id>` on the mailbox and the push
/// server, as Dash Chat writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuthorLog {
    pub author: VerifyingKey,
    pub log_id: LogId,
}

const SEPARATOR: char = '.';

impl fmt::Display for AuthorLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let log_id: String = self
            .log_id
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        write!(f, "{}{SEPARATOR}{log_id}", self.author.to_hex())
    }
}

impl FromStr for AuthorLog {
    type Err = anyhow::Error;

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        let (author, log_id) = key
            .split_once(SEPARATOR)
            .ok_or_else(|| anyhow::anyhow!("a log key has no '{SEPARATOR}': {key}"))?;
        Ok(AuthorLog {
            author: author.parse()?,
            log_id: LogId::from(log_id.parse::<Hash>()?),
        })
    }
}

impl MailboxKey for AuthorLog {
    fn to_mailbox_key(&self) -> String {
        self.to_string()
    }

    fn from_mailbox_key(key: &str) -> Result<Self, anyhow::Error> {
        key.parse()
    }
}

impl Serialize for AuthorLog {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AuthorLog {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Where the mailboxes read what this device holds: the tool's p2panda store.
#[derive(Clone)]
pub struct ToolMailboxStore {
    pub store: SqliteStore,
}

#[async_trait::async_trait]
impl MailboxStore<MailboxOperation> for ToolMailboxStore {
    async fn get_log(
        &self,
        log: &AuthorLog,
        topic: &Topic,
        from: SeqNum,
    ) -> Result<Option<Vec<MailboxOperation>>, anyhow::Error> {
        let heights = self
            .store
            .get_log_heights(&log.author, std::slice::from_ref(&log.log_id))
            .await?;
        if heights.is_none() {
            return Ok(None);
        }
        let operations: Vec<Operation> = self
            .store
            .log_entries(&log.author, &log.log_id, from.checked_sub(1), None)?
            .map_err(anyhow::Error::from)
            .and_then(|entry| async move { Ok(Operation::try_from(entry.entry)?) })
            .try_collect()
            .await?;
        Ok(Some(
            operations
                .into_iter()
                .map(|operation| MailboxOperation {
                    topic: *topic,
                    header: operation.header,
                    body: operation.body,
                })
                .collect(),
        ))
    }

    async fn get_log_heights(
        &self,
        topic: &Topic,
    ) -> Result<Vec<(AuthorLog, SeqNum)>, anyhow::Error> {
        let logs: BTreeMap<VerifyingKey, Vec<LogId>> = self.store.resolve(topic).await?;
        let mut heights = Vec::new();
        for (author, log_ids) in logs {
            let Some(log_heights) = self.store.get_log_heights(&author, &log_ids).await? else {
                continue;
            };
            heights.extend(
                log_heights
                    .into_iter()
                    .map(|(log_id, height)| (AuthorLog { author, log_id }, height)),
            );
        }
        Ok(heights)
    }
}

/// p2panda only encodes a header through its own codec, so that it always
/// turns back into the exact bytes it was signed over.
mod header_bytes {
    use p2panda::operation::Header;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(header: &Header, serializer: S) -> Result<S::Ok, S::Error> {
        serde_bytes::ByteBuf::from(header.encode()).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Header, D::Error> {
        let bytes = serde_bytes::ByteBuf::deserialize(deserializer)?;
        Header::decode(&bytes).map_err(serde::de::Error::custom)
    }
}
