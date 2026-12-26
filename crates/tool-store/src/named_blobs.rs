use tool::{Author, BlobHash, TopicId};

use crate::{StoreError, ToolStore, operations::queries};

pub struct NamedBlob {
    pub blob: BlobHash,
    pub topic: TopicId,
    pub author: Author,
}

impl ToolStore {
    /// Also those of operations that still wait to be validated.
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

    pub fn topic_naming_blob(&self, blob: &BlobHash) -> Result<Option<TopicId>, StoreError> {
        Ok(queries::topic_naming_blob(
            &self.database.lock().connection,
            blob,
        )?)
    }
}
