import { f7 } from 'framework7-svelte';

import { closedWith } from './dialogs';
import { m } from './paraglide/messages.js';

export type PermissionAnswer = 'always' | 'once' | 'refused';

interface PermissionQuestion {
	title: string;
	text?: string;
	refuseText?: string;
	cssClass?: string;
	/** Puts more than text in the question, and gives what takes it away.
	 * `setCanAllow` turns both ways of allowing on and off. */
	mountContent?: (
		target: HTMLElement,
		setCanAllow: (canAllow: boolean) => void,
	) => () => void;
}

/** Gives null if they leave without deciding, or the tool that asks closes. */
export function askPermission(
	{ title, text, refuseText, cssClass, mountContent }: PermissionQuestion,
	toolClosed: AbortSignal,
): Promise<PermissionAnswer | null> {
	return new Promise(resolve => {
		const dialog = f7.dialog.create({
			title,
			text,
			content: mountContent && '<div class="permission-content"></div>',
			cssClass,
			// As a system's: what a tool asks for is answered, not tapped away.
			closeByBackdropClick: false,
			destroyOnClose: true,
			// One under the other, as Android's own: always, this time, no.
			verticalButtons: true,
			buttons: [
				{
					text: m.permission_allow_always(),
					strong: true,
					onClick: () => resolve('always'),
				},
				{ text: m.permission_allow_once(), onClick: () => resolve('once') },
				{
					text: refuseText ?? m.permission_refuse(),
					onClick: () => resolve('refused'),
				},
			],
		});
		const [always, once, refuse] = dialog.el.querySelectorAll('button');
		always.dataset.testid = 'permission-allow';
		once.dataset.testid = 'permission-allow-once';
		refuse.dataset.testid = 'permission-refuse';
		const unmountContent = mountContent?.(
			dialog.el.querySelector('.permission-content')!,
			canAllow => {
				for (const button of [always, once]) {
					button.disabled = !canAllow;
					button.classList.toggle('disabled', !canAllow);
				}
			},
		);
		closedWith(dialog, toolClosed, () => {
			resolve(null);
			unmountContent?.();
		});
		dialog.open();
	});
}
