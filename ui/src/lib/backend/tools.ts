import { signal } from 'signalium';

import { type ToolChangeRequests, commands } from '../bindings';
import { subscribe } from '../subscriptions';

export const tools = {
	changeRequests: signal<Record<string, ToolChangeRequests>>({}),

	watchChangeRequests() {
		subscribe<Record<string, ToolChangeRequests>>(
			'subscribe_to_change_requests',
			{},
			requests => {
				tools.changeRequests.value = requests;
			},
		);
	},

	catchUpOnChangeRequests: commands.catchUpOnChangeRequests,
	check: commands.checkTool,
	install: commands.install,
	cancelInstall: commands.cancelInstall,
	share: commands.shareTool,
	saveFile: commands.saveToolFile,
	clone: commands.cloneTool,
	delete: commands.deleteTool,
	showWindow: commands.showToolWindow,
	takeOpenedFiles: commands.takeOpenedFiles,
};
