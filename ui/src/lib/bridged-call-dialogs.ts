import { f7 } from 'framework7-svelte';
import { mount, unmount } from 'svelte';

import BridgedCallTargets from './BridgedCallTargets.svelte';
import {
	type BridgedCallPermissions,
	type PermissionsDecision,
	commands,
} from './bindings';
import { orTellWhy } from './dialogs';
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
		const decision = await askForPermissions(needed);
		if (!decision) return false;
		const { caller, functionHash, targets } = needed.permissions;
		const shown = targets.map(({ toolId }) => toolId);
		const saved = await orTellWhy(m.bridged_call_save_failed(), async () => {
			await mutate(
				commands.setBridgedCallPermissions(
					caller,
					functionHash,
					shown,
					decision,
				),
			);
			return true;
		});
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
			whenLeft(dialog, () => resolve(false));
		});
	},
};

/** For when the tool that asked is no longer on screen. */
export function dismissQuestions() {
	dismissQuestion();
}

/** Calls `leave` once: when the dialog closes, which Android's back button
 * does with no answer, or when the question is dismissed. */
function whenLeft(
	dialog: ReturnType<typeof f7.dialog.create>,
	leave: () => void,
) {
	let hasLeft = false;
	const leaveOnce = () => {
		if (!hasLeft) leave();
		hasLeft = true;
	};
	dialog.on('closed', leaveOnce);
	dismissQuestion = () => {
		if (hasLeft) return;
		// Also when it still waits for another dialog to close.
		dialog.close();
		leaveOnce();
	};
}

function question(permissions: BridgedCallPermissions): string {
	const caller = { caller: escapeHtml(permissions.callerName) };
	if (permissions.readOnly) return m.bridged_call_reads(caller);
	if (permissions.destructive) return m.bridged_call_changes(caller);
	return m.bridged_call_adds(caller);
}

/** Gives nothing if they leave without deciding. */
function askForPermissions({
	permissions,
	callTargets,
	targetsToCall,
}: Parameters<
	Person['decidePermissions']
>[0]): Promise<PermissionsDecision | null> {
	const choosesOne = callTargets === 'one';
	const undecided = permissions.targets
		.filter(({ permission }) => permission === null)
		.map(({ toolId }) => toolId);
	const isFirstTime = targetsToCall.length === 0;
	const isClear = !choosesOne || undecided.length === 1;
	let chosen = isFirstTime && isClear ? undecided : targetsToCall;
	const canStayAsItWas = undecided.length > 0 && !isFirstTime;

	const allowing = (toolIds: string[]): PermissionsDecision =>
		choosesOne && toolIds.length > 0
			? { kind: 'prefer', target: toolIds[0] }
			: { kind: 'grant', targets: toolIds };

	return new Promise(resolve => {
		const dialog = f7.dialog.create({
			title: question(permissions),
			text: `«${escapeHtml(permissions.title)}»`,
			content: '<div class="bridged-call-targets"></div>',
			cssClass: 'bridged-call-dialog',
			// As a system's: what a tool asks for is answered, not tapped away.
			closeByBackdropClick: false,
			destroyOnClose: true,
			buttons: [
				{
					text: canStayAsItWas
						? m.bridged_call_leave_as_it_was()
						: m.bridged_call_refuse(),
					onClick: () => resolve(allowing(canStayAsItWas ? targetsToCall : [])),
				},
				{
					text: m.bridged_call_allow(),
					strong: true,
					onClick: () => resolve(allowing(chosen)),
				},
			],
		});
		const [refuse, allow] = dialog.el.querySelectorAll('button');
		refuse.dataset.testid = canStayAsItWas
			? 'bridged-call-leave'
			: 'bridged-call-refuse';
		allow.dataset.testid = 'bridged-call-allow';
		const choose = (toolIds: string[]) => {
			chosen = toolIds;
			allow.disabled = chosen.length === 0;
			allow.classList.toggle('disabled', allow.disabled);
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
		whenLeft(dialog, () => {
			resolve(null);
			void unmount(targets);
		});
		dialog.open();
	});
}
