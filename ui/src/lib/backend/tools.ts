import { commands } from '../bindings';
import { mutate } from '../queries/client';

export const tools = {
	catchUpOnChangeRequests: commands.catchUpOnChangeRequests,
	check: commands.checkTool,
	install: (pendingId: string) => mutate(commands.install(pendingId)),
	cancelInstall: commands.cancelInstall,
	share: commands.shareTool,
	saveFile: commands.saveToolFile,
	clone: (toolId: string, name: string) =>
		mutate(commands.cloneTool(toolId, name)),
	delete: (toolId: string) => mutate(commands.deleteTool(toolId)),
	showWindow: commands.showToolWindow,
	takeOpenedFiles: commands.takeOpenedFiles,
};
