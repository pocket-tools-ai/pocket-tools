import { commands } from '../bindings';
import { mutate } from '../queries/client';
import { ToolApi } from '../tool-api';
import { toolFileUrl } from './tool-files';

export const editor = {
	open: commands.openEditor,
	create: commands.createInEditor,
	renameDraft: (editorId: string, name: string) =>
		mutate(commands.renameDraft(editorId, name)),
	requestChange: (editorId: string, request: string) =>
		mutate(commands.requestChange(editorId, request)),
	askQuestion: (editorId: string, question: string) =>
		mutate(commands.askQuestion(editorId, question)),
	stopRequest: commands.stopRequest,
	finish: (editorId: string) => mutate(commands.finishEditing(editorId)),
	discard: (editorId: string) => mutate(commands.discardEditing(editorId)),

	openChangeRequest: commands.openChangeRequest,
	describeChangeRequest: (editorId: string) =>
		mutate(commands.describeChangeRequest(editorId)),
	resolveConflicts: (editorId: string) =>
		mutate(commands.resolveConflicts(editorId)),
	declineChangeRequest: (editorId: string) =>
		mutate(commands.declineChangeRequest(editorId)),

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
