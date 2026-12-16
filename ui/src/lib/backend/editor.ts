import { commands } from '../bindings';
import { byMessage } from '../errors';
import { mutate } from '../queries/client';
import { ToolApi } from '../tool-api';
import { toolFileUrl } from './tool-files';

// The tool editor tells its failures apart by their message (`stopped`,
// `signed-out`, `unpaid`) until it reads their kind.
export const editor = {
	open: (toolId: string) => byMessage(commands.openEditor(toolId)),
	create: (name: string) => byMessage(commands.createInEditor(name)),
	renameDraft: (editorId: string, name: string) =>
		byMessage(mutate(commands.renameDraft(editorId, name))),
	requestChange: (editorId: string, request: string) =>
		byMessage(mutate(commands.requestChange(editorId, request))),
	askQuestion: (editorId: string, question: string) =>
		byMessage(mutate(commands.askQuestion(editorId, question))),
	stopRequest: (editorId: string) => byMessage(commands.stopRequest(editorId)),
	finish: (editorId: string) =>
		byMessage(mutate(commands.finishEditing(editorId))),
	discard: (editorId: string) =>
		byMessage(mutate(commands.discardEditing(editorId))),

	openChangeRequest: (toolId: string, changeRequest: string) =>
		byMessage(commands.openChangeRequest(toolId, changeRequest)),
	describeChangeRequest: (editorId: string) =>
		byMessage(mutate(commands.describeChangeRequest(editorId))),
	resolveConflicts: (editorId: string) =>
		byMessage(mutate(commands.resolveConflicts(editorId))),
	declineChangeRequest: (editorId: string) =>
		byMessage(mutate(commands.declineChangeRequest(editorId))),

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
