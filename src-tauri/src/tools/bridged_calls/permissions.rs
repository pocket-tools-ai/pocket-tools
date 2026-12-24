//! Which tools may answer a bridged call, and which does when only one
//! should: what the person decided, among those that can.

use serde::Serialize;
use tool::{DefinitionHash, NetworkId, Tool, mcp::Definition};

use crate::{
    app_node::{BridgedCall, DecidedPermissions, Permission, PersonalOp},
    tools::{Tools, ToolsError},
};

/// Who can answer a definition that `caller` calls, and what the person has
/// said of each.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BridgedCallPermissions {
    pub caller: NetworkId,
    pub caller_name: String,
    pub definition: DefinitionHash,
    pub title: String,
    pub read_only: bool,
    /// Whether it may change or delete what is there, not only add to it.
    pub destructive: bool,
    pub targets: Vec<Target>,
    /// `callOne`: of those granted, only the preferred answers.
    pub only_one: bool,
    /// Those that answer as things are.
    pub answering: Vec<NetworkId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub tool_id: NetworkId,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

/// Which of `targets` answer.
fn answering(targets: &[Target], decided: &DecidedPermissions, only_one: bool) -> Vec<NetworkId> {
    let granted = |target: &&Target| target.permission == Some(Permission::Granted);
    let granted: Vec<NetworkId> = targets
        .iter()
        .filter(granted)
        .map(|target| target.tool_id)
        .collect();
    if !only_one {
        return granted;
    }
    match decided.preferred {
        // When it can't any more, no other takes its place unasked.
        Some(preferred) if granted.contains(&preferred) => vec![preferred],
        None if granted.len() == 1 => granted,
        _ => Vec::new(),
    }
}

impl Tools {
    /// Whether there is something for the person to decide: a target they
    /// said nothing of, or who answers when none does though they granted
    /// some.
    pub(super) fn is_undecided(&self, permissions: &BridgedCallPermissions) -> bool {
        let BridgedCallPermissions { targets, .. } = permissions;
        if targets.is_empty() || targets.iter().any(|target| target.permission.is_none()) {
            return !targets.is_empty();
        }
        let decided = self.decided_permissions(permissions.caller, permissions.definition);
        permissions.answering.is_empty() && decided.granted().next().is_some()
    }

    fn decided_permissions(
        &self,
        caller: NetworkId,
        definition: DefinitionHash,
    ) -> DecidedPermissions {
        let personal = self.node.personal();
        let decided = personal
            .borrow()
            .decided_permissions
            .get(&(caller, definition))
            .cloned();
        decided.unwrap_or_default()
    }

    pub(super) async fn permissions_of_call(
        &self,
        caller: &Tool,
        definition: &Definition,
        only_one: bool,
    ) -> BridgedCallPermissions {
        let caller_id = caller.network_id();
        let decided = self.decided_permissions(caller_id, definition.hash);
        let mut targets = Vec::new();
        for record in self.recorded() {
            let tool_id = record.network_id;
            if tool_id == caller_id {
                continue;
            }
            // One whose files no longer make a tool exposes nothing.
            let tool = self.get(tool_id).await;
            if tool.is_ok_and(|tool| tool.exposed_definition(&definition.hash).is_some()) {
                targets.push(Target {
                    tool_id,
                    permission: decided.permissions.get(&tool_id).copied(),
                });
            }
        }
        BridgedCallPermissions {
            caller: caller_id,
            caller_name: caller.name().to_string(),
            definition: definition.hash,
            title: definition.title.clone(),
            read_only: definition.is_read_only(),
            destructive: definition.is_destructive(),
            answering: answering(&targets, &decided, only_one),
            targets,
            only_one,
        }
    }

    /// Each definition the tool consumes of which the person has said
    /// something.
    pub async fn bridged_call_permissions(
        &self,
        tool_id: NetworkId,
    ) -> Result<Vec<BridgedCallPermissions>, ToolsError> {
        let tool = self.get(tool_id).await?;
        let mut permissions_of_calls = Vec::new();
        for definition in tool.consumed().values() {
            let decided = self.decided_permissions(tool_id, definition.hash);
            if decided.permissions.is_empty() {
                continue;
            }
            let only_one = decided.preferred.is_some();
            let permissions = self.permissions_of_call(&tool, definition, only_one);
            permissions_of_calls.push(permissions.await);
        }
        Ok(permissions_of_calls)
    }

    /// Keeps what the person chose among the targets they were shown.
    pub async fn set_bridged_call_permissions(
        &self,
        caller: NetworkId,
        definition: DefinitionHash,
        only_one: bool,
        chosen: Vec<NetworkId>,
        not_chosen: Vec<NetworkId>,
    ) -> Result<(), ToolsError> {
        let decided = self.decided_permissions(caller, definition);
        let granted: Vec<_> = decided.granted().collect();
        let denied = if chosen.is_empty() {
            // Also those gone, or they would be asked about again.
            [not_chosen, granted].concat()
        } else if only_one {
            // Choosing which answers takes no permission from another.
            let undecided = not_chosen.into_iter();
            undecided.filter(|it| !granted.contains(it)).collect()
        } else {
            not_chosen
        };
        let call = |target| BridgedCall {
            caller,
            definition,
            target,
        };
        for target in denied {
            self.node
                .publish(PersonalOp::DenyBridgedCallPermission(call(target)))
                .await?;
        }
        for target in chosen {
            self.node
                .publish(PersonalOp::GrantBridgedCallPermission(call(target)))
                .await?;
            if only_one {
                self.node
                    .publish(PersonalOp::SetPreferredBridgedCallTarget(call(target)))
                    .await?;
            }
        }
        Ok(())
    }
}
