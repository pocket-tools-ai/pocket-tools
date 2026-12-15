//! Where a tool's hashes and keys meet p2panda's own: the same bytes, which
//! p2panda signs and syncs by and the tool's store and rules know by type.

use iroh::EndpointId;
use p2panda::{VerifyingKey, operation::Header};
use tool::{Author, OpHash, TopicId};

/// Whoever signs with this key.
pub fn author(key: &VerifyingKey) -> Author {
    Author::from(*key.as_bytes())
}

/// Nothing for bytes that are no key: an author read from a tool's files or
/// a tool's call is whatever was written there.
pub(crate) fn verifying_key(author: &Author) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(author.as_bytes()).ok()
}

/// Where the author's device is dialed: its key is its address in the
/// tool's network.
pub(crate) fn endpoint_id(author: &Author) -> Option<EndpointId> {
    EndpointId::from_bytes(author.as_bytes()).ok()
}

pub(crate) fn op_hash(header: &Header) -> OpHash {
    OpHash::from(*header.hash().as_bytes())
}

pub(crate) fn p2panda_topic(topic_id: &TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}
