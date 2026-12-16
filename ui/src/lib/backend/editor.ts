import { commands } from '../bindings';
import { ToolApi } from '../tool-api';
import { toolFileUrl } from './tool-files';

export const editor = {
	open: commands.openEditor,
	create: commands.createInEditor,
	renameDraft: commands.renameDraft,
	requestChange: commands.requestChange,
	askQuestion: commands.askQuestion,
	stopRequest: commands.stopRequest,
	finish: commands.finishEditing,
	discard: commands.discardEditing,

	openChangeRequest: commands.openChangeRequest,
	describeChangeRequest: commands.describeChangeRequest,
	resolveConflicts: commands.resolveConflicts,
	declineChangeRequest: commands.declineChangeRequest,

	draftUrl: (editorId: string, path: string) =>
		toolFileUrl(`${editorId}.draft`, path),
	/** Answered by the editor's stand-in backend. */
	draftApi: (editorId: string) => new ToolApi({ editor: editorId }),

	/** The files a check renders, with a probe in `index.html` that reports
	 * what the page shows. */
	renderUrl: (editorId: string, path: string) =>
		toolFileUrl(`${editorId}.render`, path),
	/** Answered by a copy of the editor's stand-in backend, on the files
	 * rendered, apart from the draft on show. */
	renderApi: (editorId: string) => new ToolApi({ render: editorId }),
	draftRendered: commands.draftRendered,
};
