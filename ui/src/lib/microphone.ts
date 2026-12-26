import { f7 } from 'framework7-svelte';

import { type Permission, commands } from './bindings';
import { alertOnFailure, callOnceClosed } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { toolQueries } from './queries/tools';

export function saveMicrophonePermission(
	toolId: string,
	permission: Permission,
) {
	return alertOnFailure(m.bridged_call_save_failed(), async () => {
		await mutate(commands.setMicrophonePermission(toolId, permission));
		return true;
	});
}

/** The microphone of a tool on screen, for as long as it is. */
export class ToolMicrophone {
	private toolId: string;
	private allowedForNow = false;
	private hasLeft = false;
	private asking?: Promise<boolean>;
	private dismissQuestion = () => {};

	constructor(toolId: string) {
		this.toolId = toolId;
	}

	/** Resolves once the tool's next request for the microphone will be let
	 * through, which the person is asked about if they have not said. */
	letToolRequestIt = async () => {
		// Asked twice while the question is there, it is the same question.
		this.asking ??= this.isAllowed().finally(() => (this.asking = undefined));
		if (!(await this.asking) || this.hasLeft)
			throw new Error('the person does not let the tool use the microphone');
		await commands.expectMicrophoneRequest();
	};

	/** For when the tool is no longer on screen. */
	leave() {
		this.hasLeft = true;
		this.dismissQuestion();
	}

	private async isAllowed() {
		if (this.allowedForNow) return true;
		const tool = await queryClient.query(toolQueries.about(this.toolId));
		if (tool.microphonePermission)
			return tool.microphonePermission === 'granted';
		if (this.hasLeft) return false;
		const answer = await this.ask(tool.name);
		if (answer === 'always')
			return (await saveMicrophonePermission(this.toolId, 'granted')) ?? false;
		if (answer === 'never')
			await saveMicrophonePermission(this.toolId, 'denied');
		this.allowedForNow = answer === 'once';
		return this.allowedForNow;
	}

	/** Gives nothing if they leave without deciding. */
	private ask(name: string) {
		return new Promise<'always' | 'once' | 'never' | null>(resolve => {
			const dialog = f7.dialog.create({
				title: m.microphone_ask({ tool: escapeHtml(name) }),
				text: m.microphone_ask_hint({ tool: escapeHtml(name) }),
				// As the one for bridged calls, and as Android's own.
				closeByBackdropClick: false,
				destroyOnClose: true,
				verticalButtons: true,
				buttons: [
					{
						text: m.bridged_call_allow_always(),
						strong: true,
						onClick: () => resolve('always'),
					},
					{
						text: m.bridged_call_allow_once(),
						onClick: () => resolve('once'),
					},
					{
						text: m.bridged_call_refuse(),
						onClick: () => resolve('never'),
					},
				],
			});
			const [always, once, never] = dialog.el.querySelectorAll('button');
			always.dataset.testid = 'microphone-allow';
			once.dataset.testid = 'microphone-allow-once';
			never.dataset.testid = 'microphone-refuse';
			this.dismissQuestion = callOnceClosed(dialog, () => resolve(null));
			dialog.open();
		});
	}
}
