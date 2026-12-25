//! What the author needs to try a change request before answering it.

use std::time::Duration;

use tool::{OpHash, ToolBundle};

use super::{VersionRefusal, compile};
use crate::{ToolNode, ToolNodeError};

#[derive(Clone, Debug)]
pub struct RequestBundles {
    pub merge_base: ToolBundle,
    pub requested: ToolBundle,
}

impl ToolNode {
    /// The bundle of a waiting change request and that of the version it was
    /// made on, for the tool's author. Waits for each to arrive, up to
    /// `patience`, and refuses a request whose rules are not the ones it
    /// names.
    pub async fn change_request_bundles(
        &self,
        change_request: OpHash,
        patience: Duration,
    ) -> Result<RequestBundles, ToolNodeError> {
        let request = self.versions().waiting_change_request(change_request)?;
        let arrived = async |bundle| {
            let arrived = self.blobs().bundle_once_arrived(bundle, patience).await;
            arrived.ok_or(VersionRefusal::ChangeNotArrived)
        };
        let requested = arrived(request.version.bundle).await?;
        let tool = compile(requested.clone()).await?;
        let tool = tool.map_err(VersionRefusal::NotATool)?;
        if tool.rules_hash() != request.version.rules {
            return Err(VersionRefusal::NotTheRulesItNames.into());
        }
        Ok(RequestBundles {
            merge_base: arrived(request.merge_base.bundle).await?,
            requested,
        })
    }
}
