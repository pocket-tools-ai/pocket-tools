import { signal } from 'signalium';

import type { InstalledTool } from '../bindings';
import { m } from '../paraglide/messages.js';
import { subscribe } from '../subscriptions';
import { toolFileUrl } from './tool-files';

export interface Tool {
	id: string;
	name: string;
	/** Missing when its files no longer make a tool. */
	iconUrl?: string;
}

function listed({ id, manifest }: InstalledTool): Tool {
	if (!manifest) return { id, name: m.tool_broken() };
	return { id, name: manifest.name, iconUrl: toolFileUrl(id, manifest.icon) };
}

export const personal = {
	tools: signal<Tool[]>([]),

	/** Resolves once the installed tools are known, so the launcher never
	 * shows as empty while they load; they then stay in sync. */
	watchTools(): Promise<void> {
		return new Promise(resolve => {
			subscribe<InstalledTool[]>('subscribe_to_tools', {}, installed => {
				personal.tools.value = installed.map(listed);
				resolve();
			});
		});
	},
};
