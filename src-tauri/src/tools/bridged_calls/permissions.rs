//! Which tools can answer a bridged call, and what the person decided of
//! each.

use serde::{Deserialize, Serialize};
use tool::{FunctionHash, NetworkId, Tool, functions::FunctionDefinition};

use crate::{
    app_node::{BridgedCall, DecidedPermissions, Permission, PersonalOp},
    tools::{Tools, ToolsError},
};

/// Who can answer a function that `caller` calls, and what the person has
/// decided of each.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BridgedCallPermissions {
    pub caller: NetworkId,
    pub caller_name: String,
    pub function_hash: FunctionHash,
    pub title: String,
    pub read_only: bool,
    /// Whether it may change or delete what is there, not only add to it.
    pub destructive: bool,
    pub targets: Vec<Target>,
    /// The one that answers when only one should. It may be one that can't
    /// any more.
    pub preferred: Option<NetworkId>,
    /// Whether one that can't answer any more was granted.
    #[serde(skip)]
    granted_is_gone: bool,
}

/// How many of the targets granted a call goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CallTargets {
    /// `callOne`: the preferred.
    One,
    /// `callAll`.
    All,
}

/// What the person decides of the targets they are shown.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PermissionsDecision {
    /// These are granted and the others denied.
    Grant {
        targets: Vec<NetworkId>,
        preferred: Option<NetworkId>,
    },
    /// This one answers when only one should. It takes no permission from
    /// those that have it.
    Prefer { target: NetworkId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub tool_id: NetworkId,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

impl BridgedCallPermissions {
    pub(super) fn targets_to_call(&self, call_targets: CallTargets) -> Vec<NetworkId> {
        let is_granted = |target: &&Target| target.permission == Some(Permission::Granted);
        let granted = self.targets.iter().filter(is_granted);
        let granted: Vec<NetworkId> = granted.map(|target| target.tool_id).collect();
        match (call_targets, self.preferred) {
            (CallTargets::All, _) => granted,
            // When it can't any more, no other takes its place unasked.
            (CallTargets::One, Some(preferred)) if granted.contains(&preferred) => {
                vec![preferred]
            }
            (CallTargets::One, None) if granted.len() == 1 => granted,
            (CallTargets::One, _) => Vec::new(),
        }
    }

    /// A target they decided nothing of, or which to call when there is none
    /// though they granted some.
    pub(super) fn has_something_to_decide(&self, call_targets: CallTargets) -> bool {
        let is_undecided = |target: &Target| target.permission.is_none();
        let is_granted = |target: &Target| target.permission == Some(Permission::Granted);
        let granted_some = self.granted_is_gone || self.targets.iter().any(is_granted);
        let none_to_call = self.targets_to_call(call_targets).is_empty();
        !self.targets.is_empty()
            && (self.targets.iter().any(is_undecided) || (none_to_call && granted_some))
    }
}

impl Tools {
    fn decided_permissions(
        &self,
        caller: NetworkId,
        function_hash: FunctionHash,
    ) -> DecidedPermissions {
        let personal = self.node.personal();
        let decided = personal
            .borrow()
            .decided_permissions
            .get(&(caller, function_hash))
            .cloned();
        decided.unwrap_or_default()
    }

    pub(super) async fn permissions_of_call(
        &self,
        caller: &Tool,
        definition: &FunctionDefinition,
    ) -> BridgedCallPermissions {
        let caller_id = caller.network_id();
        let decided = self.decided_permissions(caller_id, definition.hash);
        let mut targets = Vec::new();
        for record in self.recorded() {
            let tool_id = record.network_id;
            if tool_id == caller_id {
                continue;
            }
            // One whose files no longer make a tool has no functions.
            let tool = self.get(tool_id).await;
            if tool.is_ok_and(|tool| tool.function(&definition.hash).is_some()) {
                targets.push(Target {
                    tool_id,
                    permission: decided.permissions.get(&tool_id).copied(),
                });
            }
        }
        BridgedCallPermissions {
            caller: caller_id,
            caller_name: caller.name().to_string(),
            function_hash: definition.hash,
            title: definition.title.clone(),
            read_only: definition.is_read_only(),
            destructive: definition.is_destructive(),
            preferred: decided.preferred,
            granted_is_gone: decided
                .granted()
                .any(|granted| targets.iter().all(|target| target.tool_id != granted)),
            targets,
        }
    }

    /// Each external function of the tool of which the person has said
    /// something.
    pub async fn bridged_call_permissions(
        &self,
        tool_id: NetworkId,
    ) -> Result<Vec<BridgedCallPermissions>, ToolsError> {
        let tool = self.get(tool_id).await?;
        let mut permissions_of_calls = Vec::new();
        for definition in tool.external_functions().values() {
            let decided = self.decided_permissions(tool_id, definition.hash);
            if decided.permissions.is_empty() {
                continue;
            }
            let permissions = self.permissions_of_call(&tool, definition);
            permissions_of_calls.push(permissions.await);
        }
        Ok(permissions_of_calls)
    }

    /// Keeps what the person decided of the targets they were `shown`.
    pub async fn set_bridged_call_permissions(
        &self,
        caller: NetworkId,
        function_hash: FunctionHash,
        shown: Vec<NetworkId>,
        decision: PermissionsDecision,
    ) -> Result<(), ToolsError> {
        let decided = self.decided_permissions(caller, function_hash);
        let (granted, denied, preferred) = match decision {
            PermissionsDecision::Prefer { target } => {
                let is_undecided = |shown: &NetworkId| !decided.permissions.contains_key(shown);
                let others = shown.into_iter().filter(|shown| *shown != target);
                let denied: Vec<_> = others.filter(is_undecided).collect();
                (vec![target], denied, Some(target))
            }
            PermissionsDecision::Grant { targets, preferred } => {
                let mut denied = shown;
                if targets.is_empty() {
                    // Also those gone, or they would be asked about again.
                    denied.extend(decided.granted());
                }
                denied.retain(|denied| !targets.contains(denied));
                (targets, denied, preferred)
            }
        };
        let call = |target| BridgedCall {
            caller,
            function_hash,
            target,
        };
        let deny = denied
            .into_iter()
            .map(|target| PersonalOp::DenyBridgedCallPermission(call(target)));
        let grant = granted
            .into_iter()
            .map(|target| PersonalOp::GrantBridgedCallPermission(call(target)));
        let prefer =
            preferred.map(|target| PersonalOp::SetPreferredBridgedCallTarget(call(target)));
        for operation in deny.chain(grant).chain(prefer) {
            self.node.publish(operation).await?;
        }
        Ok(())
    }
}
