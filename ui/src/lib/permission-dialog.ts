import { f7 } from 'framework7-svelte';

import { closedWith } from './dialogs';
import { m } from './paraglide/messages.js';

export type PermissionAnswer = 'always' | 'once' | 'refused';

interface PermissionQuestion {
	title: string;
	text?: string;
	/** In place of the one in `text`, once it is known. */
	laterIconUrl?: Promise<string | null>;
	/** False where nothing they say is kept. */
	canAllowAlways?: boolean;
}

/** Null if they leave without deciding, or the tool closes. */
export function askPermission(
	{ title, text, laterIconUrl, canAllowAlways = true }: PermissionQuestion,
	toolClosed: AbortSignal,
): Promise<PermissionAnswer | null> {
	return new Promise(resolve => {
		const dialog = f7.dialog.create({
			title,
			text,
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
					text: m.permission_refuse(),
					onClick: () => resolve('refused'),
				},
			],
		});
		const buttons = [...dialog.el.querySelectorAll('button')];
		const [once, refuse] = buttons.slice(-2);
		if (canAllowAlways) buttons[0].dataset.testid = 'permission-allow';
		once.dataset.testid = 'permission-allow-once';
		refuse.dataset.testid = 'permission-refuse';
		laterIconUrl
			?.then(iconUrl => {
				const icon = dialog.el.querySelector('img');
				if (icon && iconUrl) icon.src = iconUrl;
			})
			.catch(error => console.warn('there is no icon to show:', error));
		closedWith(dialog, toolClosed, () => resolve(null));
		dialog.open();
	});
}
