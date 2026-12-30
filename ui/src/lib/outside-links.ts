import { type Permission, commands } from './bindings';
import { doneOrAlert, toast } from './dialogs';
import globeUrl from './globe.svg';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { askPermission } from './permission-dialog';
import { permissionSubject } from './permission-reason';
import { mutate, queryClient } from './queries/client';
import { toolQueries } from './queries/tools';

export function saveOutsideLinksPermission(
	toolId: string,
	permission: Permission,
) {
	return doneOrAlert(m.permission_save_failed(), () =>
		mutate(commands.setOutsideLinksPermission(toolId, permission)),
	);
}

/** A tool can't make this up: the browser says it of the app's own page when
 * the person taps in the tool's frame. */
const hasPersonJustTapped = () => navigator.userActivation?.isActive === true;

// A tap counts for some seconds, in which a tool could open one after another.
const ONE_LINK_EVERY_MS = 1000;

export class OutsideLinks {
	private toolClosed: AbortSignal;
	private isAsking = false;
	private lastOpenedAt = -Infinity;

	constructor(toolClosed: AbortSignal) {
		this.toolClosed = toolClosed;
	}

	openFromTool = (toolId: string, address: string) =>
		this.open(address, async domain => {
			const tool = await queryClient.query(toolQueries.tool(toolId));
			if (tool.outsideLinksPermission === 'granted') return true;
			if (tool.outsideLinksPermission === 'denied') {
				toast(m.outside_links_denied({ tool: escapeHtml(tool.name) }));
				return false;
			}
			const answer = await this.ask(tool.name, domain, true);
			if (answer === 'always')
				return saveOutsideLinksPermission(toolId, 'granted');
			if (answer === 'refused')
				await saveOutsideLinksPermission(toolId, 'denied');
			return answer === 'once';
		});

	/** Nothing the person says of a draft is kept. */
	openFromDraft = (draftName: string, address: string) =>
		this.open(
			address,
			async domain => (await this.ask(draftName, domain, false)) === 'once',
		);

	private async open(
		address: string,
		isAllowed: (domain: string) => Promise<boolean>,
	) {
		if (!hasPersonJustTapped())
			throw new Error('a link opens only when the person taps it');
		const url = new URL(address);
		if (!/^https?:$/.test(url.protocol))
			throw new Error('only links to the web open outside the tool');
		if (this.isAsking) throw new Error('another link waits for the person');
		this.isAsking = true;
		try {
			if (!(await isAllowed(url.hostname)) || this.toolClosed.aborted)
				throw new Error('the person does not let the tool open it');
		} finally {
			this.isAsking = false;
		}
		if (performance.now() - this.lastOpenedAt < ONE_LINK_EVERY_MS)
			throw new Error('a tap opens one link');
		this.lastOpenedAt = performance.now();
		const isOpened = await doneOrAlert(m.outside_link_open_failed(), () =>
			commands.openOutsideLink(url.href),
		);
		if (!isOpened) throw new Error('the system could not open it');
	}

	private ask(toolName: string, domain: string, canAllowAlways: boolean) {
		return askPermission(
			{
				title: m.outside_link_ask({ tool: escapeHtml(toolName) }),
				text: permissionSubject({ subject: domain, iconUrl: globeUrl }),
				canAllowAlways,
			},
			this.toolClosed,
		);
	}
}
