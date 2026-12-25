import { f7 } from 'framework7-svelte';
import { mount, unmount } from 'svelte';

import BridgedCallTargets from './BridgedCallTargets.svelte';
import { type BridgedCallPermissions, commands } from './bindings';
import { alertOnFailure, callOnceClosed } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate } from './queries/client';
import type { Person } from './tool-api';

// One of the person's tools calls another: they say which may answer, over
// the tool that calls. One question at a time is on the screen.

let dismissQuestion = () => {};

/** Asks the person at the screen of the tool that calls. */
export const personOnScreen: Person = {
	async decidePermissions(needed) {
		const answer = await askForPermissions(needed);
		if (!answer) return false;
		const { caller, functionHash } = needed.permissions;
		if (answer.kind === 'once') {
			const { callTargets } = needed;
			return { caller, functionHash, callTargets, targets: answer.targets };
		}
		const { granted, denied, preferred } = answer;
		const saved = await alertOnFailure(
			m.bridged_call_save_failed(),
			async () => {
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
				return true;
			},
		);
		return saved ?? false;
	},

	confirmChange({ title, targetName }) {
		return new Promise(resolve => {
			const dialog = f7.dialog.confirm(
				m.bridged_call_confirm({
					title: escapeHtml(title),
					target: escapeHtml(targetName),
				}),
				m.bridged_call_confirm_title(),
				() => resolve(true),
			);
			dismissQuestion = callOnceClosed(dialog, () => resolve(false));
		});
	},
};

/** For when the tool that asked is no longer on screen. */
export function dismissQuestions() {
	dismissQuestion();
}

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

/** Gives nothing if they leave without deciding. */
function askForPermissions({
	permissions,
	callTargets,
	targetsToCall,
}: Parameters<
	Person['decidePermissions']
>[0]): Promise<PermissionsAnswer | null> {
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

	return new Promise(resolve => {
		const dialog = f7.dialog.create({
			title: question(permissions),
			text: `«${escapeHtml(permissions.title)}»`,
			content: '<div class="bridged-call-targets"></div>',
			cssClass: 'bridged-call-dialog',
			// As a system's: what a tool asks for is answered, not tapped away.
			closeByBackdropClick: false,
			destroyOnClose: true,
			// One under the other, as Android's own: always, this time, no.
			verticalButtons: true,
			buttons: [
				{
					text: m.bridged_call_allow_always(),
					strong: true,
					onClick: () => resolve(allowing(chosen)),
				},
				{
					text: m.bridged_call_allow_once(),
					onClick: () => resolve({ kind: 'once', targets: chosen }),
				},
				{
					text: canStayAsItWas
						? m.bridged_call_leave_as_it_was()
						: m.bridged_call_refuse(),
					onClick: () => resolve(allowing(canStayAsItWas ? targetsToCall : [])),
				},
			],
		});
		const [allow, allowOnce, refuse] = dialog.el.querySelectorAll('button');
		allow.dataset.testid = 'bridged-call-allow';
		allowOnce.dataset.testid = 'bridged-call-allow-once';
		refuse.dataset.testid = canStayAsItWas
			? 'bridged-call-leave'
			: 'bridged-call-refuse';
		const choose = (toolIds: string[]) => {
			chosen = toolIds;
			for (const button of [allow, allowOnce]) {
				button.disabled = chosen.length === 0;
				button.classList.toggle('disabled', button.disabled);
			}
		};
		choose(chosen);
		const targets = mount(BridgedCallTargets, {
			target: dialog.el.querySelector('.bridged-call-targets')!,
			props: {
				permissions,
				choosesOne,
				marksNew: !isFirstTime,
				chosenAtFirst: chosen,
				onChoose: choose,
			},
		});
		dismissQuestion = callOnceClosed(dialog, () => {
			resolve(null);
			void unmount(targets);
		});
		dialog.open();
	});
}
