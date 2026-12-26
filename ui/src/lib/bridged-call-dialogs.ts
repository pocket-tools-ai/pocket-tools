import { f7 } from 'framework7-svelte';
import { mount, unmount } from 'svelte';

import BridgedCallTargets from './BridgedCallTargets.svelte';
import { type BridgedCallPermissions, commands } from './bindings';
import { closedWith, doneOrAlert } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { mutate } from './queries/client';
import type { BridgedCallDecisions } from './tool-api';

// One of the person's tools calls another: they say which may answer, over
// the tool that calls. One question at a time is on the screen.

export const bridgedCallDialogs: BridgedCallDecisions = {
	async decidePermissions(needed, toolClosed) {
		const answer = await askForPermissions(needed, toolClosed);
		if (!answer) return false;
		const { caller, functionHash } = needed.permissions;
		if (answer.kind === 'once') {
			const { callTargets } = needed;
			return { caller, functionHash, callTargets, targets: answer.targets };
		}
		const { granted, denied, preferred } = answer;
		return doneOrAlert(m.permission_save_failed(), async () => {
			await mutate(
				commands.setBridgedCallPermissions(
					caller,
					functionHash,
					granted,
					denied,
				),
			);
			if (preferred)
				await mutate(
					commands.setPreferredBridgedCallTarget(
						caller,
						functionHash,
						preferred,
					),
				);
		});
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

/** What they said: kept, or only this time, as Android asks for its own
 * permissions. */
type PermissionsAnswer =
	| { kind: 'kept'; granted: string[]; denied: string[]; preferred?: string }
	| { kind: 'once'; targets: string[] };

/** Gives null if they leave without deciding. */
async function askForPermissions(
	{
		permissions,
		callTargets,
		targetsToCall,
	}: Parameters<BridgedCallDecisions['decidePermissions']>[0],
	toolClosed: AbortSignal,
): Promise<PermissionsAnswer | null> {
	const choosesOne = callTargets === 'one';
	const undecided = permissions.targets
		.filter(({ permission }) => permission === null)
		.map(({ toolId }) => toolId);
	const isFirstTime = targetsToCall.length === 0;
	const isClear = !choosesOne || undecided.length === 1;
	let chosen = isFirstTime && isClear ? undecided : targetsToCall;
	const canStayAsItWas = undecided.length > 0 && !isFirstTime;

	const allowing = (granted: string[]): PermissionsAnswer => {
		const others = (toolIds: string[]) =>
			toolIds.filter(toolId => !granted.includes(toolId));
		// Choosing the one that answers takes no permission from the others.
		if (choosesOne && granted.length > 0)
			return {
				kind: 'kept',
				granted,
				denied: others(undecided),
				preferred: granted[0],
			};
		const shown = permissions.targets.map(({ toolId }) => toolId);
		return { kind: 'kept', granted, denied: others(shown) };
	};

	const answer = await askPermission(
		{
			title: question(permissions),
			cssClass: 'bridged-call-dialog',
			refuseText: canStayAsItWas ? m.permission_leave_as_it_was() : undefined,
			mountContent(target, setCanAllow) {
				setCanAllow(chosen.length > 0);
				const targets = mount(BridgedCallTargets, {
					target,
					props: {
						permissions,
						choosesOne,
						marksNew: !isFirstTime,
						chosenAtFirst: chosen,
						onChoose(toolIds: string[]) {
							chosen = toolIds;
							setCanAllow(chosen.length > 0);
						},
					},
				});
				return () => void unmount(targets);
			},
		},
		toolClosed,
	);
	switch (answer) {
		case 'always':
			return allowing(chosen);
		case 'once':
			return { kind: 'once', targets: chosen };
		case 'refused':
			return allowing(canStayAsItWas ? targetsToCall : []);
		case null:
			return null;
	}
}
