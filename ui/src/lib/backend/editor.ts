import { commands } from '../bindings';
import { byMessage } from '../errors';
import { mutate } from '../queries/client';
import { ToolApi } from '../tool-api';
import { toolFileUrl } from './tool-files';

// The tool editor, and the voice model it passes them to, hear these
// failures by their message. The attempt's fail typed: the coding agent
// tells the model their message.
export const editor = {
	open: (toolId: string) => byMessage(commands.openEditor(toolId)),
	create: (name: string) => byMessage(commands.createInEditor(name)),
	renameDraft: (editorId: string, name: string) =>
		byMessage(mutate(commands.renameDraft(editorId, name))),
	finish: (editorId: string) =>
		byMessage(mutate(commands.finishEditing(editorId))),
	discard: (editorId: string) =>
		byMessage(mutate(commands.discardEditing(editorId))),

	/** What the coding agent's tools do, on the attempt at the request that
	 * runs. */
	attempt: {
		begin: (...asked: Parameters<typeof commands.attemptBegin>) =>
			mutate(commands.attemptBegin(...asked)),
		listFiles: commands.attemptListFiles,
		readFile: commands.attemptReadFile,
		startFromTemplate: commands.attemptStartFromTemplate,
		writeFile: commands.attemptWriteFile,
		editFile: commands.attemptEditFile,
		deleteFile: commands.attemptDeleteFile,
		check: commands.attemptCheck,
		isUnchecked: commands.attemptIsUnchecked,
		failingCheck: commands.attemptFailingCheck,
		commit: (editorId: string) => mutate(commands.attemptCommit(editorId)),
		abort: (editorId: string) => mutate(commands.attemptAbort(editorId)),
	},
	conversation: commands.conversation,
	keepConversation: commands.keepConversation,

	openChangeRequest: (toolId: string, changeRequest: string) =>
		byMessage(commands.openChangeRequest(toolId, changeRequest)),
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
};
