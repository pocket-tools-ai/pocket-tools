//! The node's side of a tool's versions: publishing them, and moving along
//! them.

pub(crate) mod publishing;
mod updates;

pub use updates::{Update, published_by_its_author};
