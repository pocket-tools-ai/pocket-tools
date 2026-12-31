//! Only whoever cloned a tool knows which one it came from: nothing in the clone says it.

use tool::ToolId;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::PersonalOp;

impl ToolsRuntime {
    pub async fn remember_original(
        &self,
        clone: ToolId,
        original: ToolId,
    ) -> Result<(), ToolsRuntimeError> {
        let cloned = PersonalOp::ToolCloned { clone, original };
        self.personal_space.publish(cloned).await?;
        Ok(())
    }

    /// Only the first time.
    pub async fn tell_original(&self, clone: ToolId) -> Result<Option<ToolId>, ToolsRuntimeError> {
        // Asked twice at once, it is told once.
        let _changing = self.changing.lock().await;
        let personal = self.personal_space.contents();
        let original = personal.borrow().originals_to_tell.get(&clone).copied();
        if original.is_some() {
            let told = PersonalOp::CloneToldItsOriginal { clone };
            self.personal_space.publish(told).await?;
        }
        Ok(original)
    }
}
