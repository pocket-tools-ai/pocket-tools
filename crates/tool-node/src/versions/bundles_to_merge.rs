use std::time::Duration;

use tool::{OpHash, ToolBundle};
use tool_store::Version;

use super::{VersionRefusal, compile};
use crate::{ToolNode, ToolNodeError};

/// Two versions to put into one: the one this device runs is not here.
#[derive(Clone, Debug)]
pub struct BundlesToMerge {
    /// The last that both come from.
    pub merge_base: ToolBundle,
    pub other: ToolBundle,
}

impl ToolNode {
    pub async fn change_request_bundles(
        &self,
        change_request: OpHash,
        timeout: Duration,
    ) -> Result<BundlesToMerge, ToolNodeError> {
        let request = self.versions().waiting_change_request(change_request)?;
        self.bundles_to_merge(&request.merge_base, &request.version, timeout)
            .await
    }

    pub(super) async fn bundles_to_merge(
        &self,
        merge_base: &Version,
        other: &Version,
        timeout: Duration,
    ) -> Result<BundlesToMerge, ToolNodeError> {
        let arrived = async |bundle| {
            let arrived = self.blobs().bundle_once_arrived(bundle, timeout).await;
            arrived.ok_or(VersionRefusal::ChangeNotArrived)
        };
        let other_bundle = arrived(other.bundle).await?;
        let tool = compile(other_bundle.clone()).await?;
        let tool = tool.map_err(VersionRefusal::NotATool)?;
        if tool.rules_hash() != other.rules {
            return Err(VersionRefusal::NotTheRulesItNames.into());
        }
        Ok(BundlesToMerge {
            merge_base: arrived(merge_base.bundle).await?,
            other: other_bundle,
        })
    }
}
