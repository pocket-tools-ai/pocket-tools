import { f7 } from 'framework7-svelte';

import { closedWith } from './dialogs';
import { m } from './paraglide/messages.js';

export type PermissionAnswer = 'always' | 'once' | 'refused';

interface PermissionQuestion {
	title: string;
	text?: string;
	refuseText?: string;
	cssClass?: string;
	/** False where nothing they say is kept. */
	canAllowAlways?: boolean;
	/** Gives what takes the content away. `setCanAllow` is for both ways of
	 * allowing. */
	mountContent?: (
		target: HTMLElement,
		setCanAllow: (canAllow: boolean) => void,
	) => () => void;
}

/** Null if they leave without deciding, or the tool closes. */
export function askPermission(
	{
		title,
		text,
		refuseText,
		cssClass,
		canAllowAlways = true,
		mountContent,
	}: PermissionQuestion,
	toolClosed: AbortSignal,
): Promise<PermissionAnswer | null> {
	return new Promise(resolve => {
		const dialog = f7.dialog.create({
			title,
			text,
			content: mountContent && '<div class="permission-content"></div>',
			cssClass,
			// What a tool asks for is answered, not tapped away.
			closeByBackdropClick: false,
			destroyOnClose: true,
			verticalButtons: true,
			buttons: [
				...(canAllowAlways
					? [
							{
								text: m.permission_allow_always(),
								strong: true,
								onClick: () => resolve('always'),
							},
						]
					: []),
				{
					text: m.permission_allow_once(),
					strong: !canAllowAlways,
					onClick: () => resolve('once'),
				},
				{
					text: refuseText ?? m.permission_refuse(),
					onClick: () => resolve('refused'),
				},
			],
		});
		const buttons = [...dialog.el.querySelectorAll('button')];
		const [once, refuse] = buttons.slice(-2);
		const allowing = buttons.slice(0, -1);
		if (canAllowAlways) buttons[0].dataset.testid = 'permission-allow';
		once.dataset.testid = 'permission-allow-once';
		refuse.dataset.testid = 'permission-refuse';
		const unmountContent = mountContent?.(
			dialog.el.querySelector('.permission-content')!,
			canAllow => {
				for (const button of allowing) {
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
