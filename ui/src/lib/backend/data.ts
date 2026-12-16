import { commands } from '../bindings';
import { ToolApi } from '../tool-api';
import { toolFileUrl } from './tool-files';

export const data = {
	open: commands.openTool,
	close: commands.closeTool,
	api: (toolId: string) => new ToolApi({ tool: toolId }),
	fileUrl: toolFileUrl,
};
