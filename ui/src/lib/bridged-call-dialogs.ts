import { f7 } from 'framework7-svelte';

import { type BridgedCallPermissions, commands } from './bindings';
import { decideOneByOne } from './bridged-call-decisions';
import { bridgedCallTitle } from './bridged-call-title';
import { closedWith, doneOrAlert } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { permissionReason } from './permission-reason';
import { mutate, queryClient } from './queries/client';
import { toolQueries } from './queries/tools';
import type { BridgedCallDecisions } from './tool-api';

export const bridgedCallDialogs: BridgedCallDecisions = {
	async decidePermissions(needed, toolClosed) {
		const { permissions, callTargets } = needed;
		const { caller, definitionHash } = permissions;
		const installed = await queryClient.fetchQuery(toolQueries.installed());
		const { kept, targetsForNow, isLeft } = await decideOneByOne(
			needed,
			toolId => {
				const tool = installed.find(({ id }) => id === toolId);
				return askPermission(
					{
						title: question(permissions),
						text: permissionReason({
							reason: bridgedCallTitle(permissions, installed),
							withWhom: tool?.name ?? m.tool_broken(),
							iconUrl: tool?.iconUrl,
						}),
					},
					toolClosed,
				);
			},
		);
		if (kept) {
			const { granted, denied, preferred } = kept;
			const isSaved = await doneOrAlert(
				m.permission_save_failed(),
				async () => {
					await mutate(
						commands.setBridgedCallPermissions(
							caller,
							definitionHash,
							granted,
							denied,
						),
					);
					if (preferred)
						await mutate(
							commands.setPreferredBridgedCallTarget(
								caller,
								definitionHash,
								preferred,
							),
						);
				},
			);
			if (!isSaved) return false;
		}
		if (targetsForNow)
			return { caller, definitionHash, callTargets, targets: targetsForNow };
		return !isLeft;
	},

	confirmChange({ title, targetName }, toolClosed) {
		return new Promise(resolve => {
			const dialog = f7.dialog.confirm(
				m.bridged_call_confirm({
					title: escapeHtml(title),
					target: escapeHtml(targetName),
				}),
				m.bridged_call_confirm_title(),
				() => resolve(true),
			);
			closedWith(dialog, toolClosed, () => resolve(false));
		});
	},
};

function question(permissions: BridgedCallPermissions): string {
	const caller = { caller: escapeHtml(permissions.callerName) };
	if (permissions.readOnly) return m.bridged_call_reads(caller);
	if (permissions.destructive) return m.bridged_call_changes(caller);
	return m.bridged_call_adds(caller);
}
