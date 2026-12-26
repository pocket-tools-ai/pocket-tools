use iroh::EndpointId;
use p2panda::{VerifyingKey, operation::Header};
use tool::{Author, OpHash, TopicId};

pub fn author(key: &VerifyingKey) -> Author {
    Author::from(*key.as_bytes())
}

/// None for bytes that are no key: an author read from a tool's files or call can
/// be anything.
pub(crate) fn verifying_key(author: &Author) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(author.as_bytes()).ok()
}

/// An author's key is their device's address in the tool's network.
pub(crate) fn endpoint_id(author: &Author) -> Option<EndpointId> {
    EndpointId::from_bytes(author.as_bytes()).ok()
}

pub(crate) fn op_hash(header: &Header) -> OpHash {
    OpHash::from(*header.hash().as_bytes())
}

pub(crate) fn p2panda_topic(topic_id: &TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}
