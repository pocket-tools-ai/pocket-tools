//! The blobs the operations of the tool's own topics name, which is what
//! says which ones this device should hold and where each belongs.

use tool::{Author, BlobHash, TopicId};

use crate::{StoreError, ToolStore, operations::queries};

pub struct NamedBlob {
    pub blob: BlobHash,
    pub topic: TopicId,
    /// Who wrote the operation that names it.
    pub author: Author,
}

impl ToolStore {
    /// Each blob an operation the rules have not refused names: one that
    /// still waits to be validated names its blobs too.
    pub fn blobs_named(&self) -> Result<Vec<NamedBlob>, StoreError> {
        let named = queries::blobs_named(&self.database.lock().connection)?;
        Ok(named
            .into_iter()
            .map(|(topic, author, blob)| NamedBlob {
                blob,
                topic,
                author,
            })
            .collect())
    }

    /// The topic of an operation that names the blob, if one the rules have
    /// not refused does.
    pub fn topic_naming_blob(&self, blob: &BlobHash) -> Result<Option<TopicId>, StoreError> {
        Ok(queries::topic_naming_blob(
            &self.database.lock().connection,
            blob,
        )?)
    }
}
