//! Cloning a tool: a new tool of this device's, with its own topic, name and
//! data, made from the version this device runs, with a pointer back to the
//! original. Whether the clone brings the original's data along is up to the
//! clone: the original's operations are offered to it through
//! `carriedOver`, as they were when it was cloned.

use std::sync::Arc;

use tool::{Tool, ToolBundle};
use tool_node::SnapshotRead;
use tool_registry::{ClonedFrom, Description};

use super::{
    CarriedOverOp, Tools, ToolsError, locked, off_the_runtime, versions::add_carried_over, write,
};
use crate::app_node::ToolRecord;

/// What a clone's name may be.
const MAX_NAME_CHARS: usize = 80;

impl Tools {
    /// Clones the tool as a new one called `name`; gives the clone's id.
    pub async fn clone_tool(&self, tool_id: &str, name: &str) -> Result<String, ToolsError> {
        let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
        if name.is_empty() {
            return Err(ToolsError::Refused("a clone needs a name".to_string()));
        }
        let _changing = self.changing.lock().await;
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let original_key = self.key_of(&record)?;
        let original = self.get(tool_id).await?;
        let renamed = renamed(&original, &name)?;
        let clone = off_the_runtime(move || Ok(renamed.compile()?)).await?;

        // What the original had, for the clone to take what it wants.
        let carried = self.original_data(tool_id, &original).await?;

        let key = self.registry.new_key();
        let clone = Arc::new(clone.for_tool_key(&key.to_string()));
        let cloned_from = Some(ClonedFrom {
            tool: original_key.to_string(),
            version: record.version.clone(),
        });
        let version = self
            .publish_first_version(
                &key,
                &clone,
                Some(Description {
                    name,
                    icon: None,
                    cloned_from,
                }),
            )
            .await?;
        let network_id = clone.network_id().to_hex().to_string();
        if !carried.is_empty() {
            add_carried_over(&self.files.network_dir(&network_id)?, &carried)?;
        }
        let bundle_hash = self.blobs.put(&clone.bundle().to_zip()?).await?;
        let clone_id = write(&self.files, &clone)?;
        locked(&self.compiled).insert(clone_id.clone(), clone.clone());
        self.save_record(ToolRecord {
            tool_id: clone_id.clone(),
            bundle_hash,
            network_id,
            tool_key: key.to_string(),
            version,
            local_edit: false,
            untrusted_version: None,
            shared: false,
        })
        .await?;
        self.follow_versions(&clone_id);
        Ok(clone_id)
    }

    /// Every operation of the original's public topics on this device.
    async fn original_data(
        &self,
        tool_id: &str,
        original: &Arc<Tool>,
    ) -> Result<Vec<CarriedOverOp>, ToolsError> {
        let holder = format!("cloning:{tool_id}");
        let node = self.open_as(&holder, original.clone()).await?;
        let store = node.store().clone();
        let read = off_the_runtime(move || {
            let snapshot = store.snapshot()?;
            match store.snapshot_ops(&snapshot)? {
                SnapshotRead::Ops(inputs) => Ok(inputs
                    .into_iter()
                    .map(|input| CarriedOverOp {
                        topic: input.topic,
                        op: input.op,
                    })
                    .collect()),
                SnapshotRead::Missing(missing) => Err(ToolsError::Refused(format!(
                    "this device's data reaches operations it doesn't have: {missing:?}"
                ))),
            }
        })
        .await;
        self.close(&holder).await;
        read
    }
}

/// The tool's files with its manifest renamed.
fn renamed(tool: &Tool, name: &str) -> Result<ToolBundle, ToolsError> {
    let mut files = tool.files().clone();
    let mut manifest = tool.manifest.clone();
    manifest.name = name.to_string();
    files.insert(
        "manifest.json".to_string(),
        serde_json::to_vec_pretty(&manifest)?,
    );
    Ok(ToolBundle::new(files)?)
}
