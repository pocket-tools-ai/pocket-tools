use tool::NetworkId;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{Permission, PersonalOp};

impl ToolsRuntime {
    /// None until the person decides.
    pub(super) fn microphone_permission(&self, tool_id: NetworkId) -> Option<Permission> {
        let personal = self.personal_space.contents();
        let decided = personal
            .borrow()
            .microphone_permissions
            .get(&tool_id)
            .copied();
        decided
    }

    pub async fn set_microphone_permission(
        &self,
        tool_id: NetworkId,
        permission: Permission,
    ) -> Result<(), ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        let decided = PersonalOp::SetMicrophonePermission {
            network_id: tool_id,
            permission,
        };
        self.personal_space.publish(decided).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ToolsChange,
        testing::{Device, MemRelay, shopping_list},
    };

    #[tokio::test(flavor = "multi_thread")]
    async fn what_the_person_says_is_kept_until_the_tool_is_deleted() {
        let marta = Device::new(&MemRelay::default()).await;
        let compra = marta.create(shopping_list()).await;
        let menus = marta.create(shopping_list().name("Menús")).await;
        let decided = async |tool_id| {
            let about = marta.tools.tool_info(tool_id).await.unwrap();
            about.microphone_permission
        };
        assert_eq!(decided(compra).await, None);

        for permission in [Permission::Granted, Permission::Denied] {
            let before = marta.tools.snapshot();
            let deciding = marta.tools.set_microphone_permission(compra, permission);
            deciding.await.unwrap();
            assert_eq!(decided(compra).await, Some(permission));
            assert_eq!(
                marta.tools.snapshot().changed_since(&before),
                [ToolsChange::Tool { tool_id: compra }]
            );
        }
        assert_eq!(decided(menus).await, None);

        marta.tools.uninstall(compra).await.unwrap();
        let personal = marta.tools.personal_space.contents();
        assert!(personal.borrow().microphone_permissions.is_empty());
        let refused = marta
            .tools
            .set_microphone_permission(compra, Permission::Granted);
        assert!(refused.await.is_err());
        marta.close().await;
    }
}
