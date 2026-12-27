import { f7 } from 'framework7-svelte';

import { type ChangedToolInfo, type EditorMode, commands } from '../bindings';
import { alertOnFailure, doneOrAlert, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate } from '../queries/client';
import { showEditor } from '../show-editor';
import type { Draft } from './draft';

interface HandingIn {
	label: () => string;
	confirm: () => string;
	/** Gives what to say once it is done, if anything. */
	handIn: (
		editorId: string,
		name: string,
		summary: string,
	) => Promise<string | undefined>;
	failed: () => string;
}

const HANDING_IN: Record<EditorMode, HandingIn> = {
	creating: {
		label: m.editor_save,
		confirm: m.editor_create_confirm,
		async handIn(editorId, name, summary) {
			await mutate(commands.createTool(editorId, summary));
			return m.editor_created({ name: escapeHtml(name) });
		},
		failed: m.editor_finish_failed,
	},
	editing: {
		label: m.editor_save,
		confirm: m.editor_save_confirm,
		async handIn(editorId, _, summary) {
			await mutate(commands.publishNewVersion(editorId, summary));
			return m.tool_edit_published();
		},
		failed: m.editor_finish_failed,
	},
	suggesting: {
		label: m.editor_suggest,
		confirm: m.editor_suggest_confirm,
		async handIn(editorId, _, summary) {
			await mutate(commands.createChangeRequest(editorId, summary));
			return m.tool_edit_requested();
		},
		failed: m.editor_send_failed,
	},
	tryingRequest: {
		label: m.editor_accept,
		confirm: m.editor_accept_confirm,
		async handIn(editorId, _, summary) {
			await mutate(commands.acceptChangeRequest(editorId, summary));
			return m.tool_change_request_accepted();
		},
		failed: m.editor_accept_failed,
	},
};

/** The draft is as it was: only other tools changed with it. */
const HANDING_IN_OTHER_TOOLS: Omit<HandingIn, 'label'> = {
	confirm: m.editor_save_other_tools_confirm,
	async handIn(editorId, _, summary) {
		const saved = await mutate(commands.saveOtherTools(editorId, summary));
		if (saved.length === 0) return undefined;
		return saved.some(({ isAuthor }) => isAuthor)
			? m.tool_edit_published()
			: m.tool_edit_requested();
	},
	failed: m.editor_finish_failed,
};

function changedOtherToolsTexts(
	changedOtherTools: ChangedToolInfo[],
): string[] {
	const names = (tools: ChangedToolInfo[]) =>
		escapeHtml(
			new Intl.ListFormat(getLocale()).format(tools.map(({ name }) => name)),
		);
	const mine = changedOtherTools.filter(({ isAuthor }) => isAuthor);
	const theirs = changedOtherTools.filter(({ isAuthor }) => !isAuthor);
	return [
		...(mine.length ? [m.editor_also_changes({ names: names(mine) })] : []),
		...(theirs.length
			? [m.editor_also_suggests({ names: names(theirs) })]
			: []),
	];
}

export class EditorExit {
	/** Then leaving must not drop the draft. */
	isHandingInOrDeclining = false;
	private draft: Draft;
	private leaveEditor: () => void;
	private summarizeForAuthor: () => Promise<string | undefined>;
	/** The summary is being written, and a second tap would ask twice. */
	private isSummarizing = false;

	constructor(
		draft: Draft,
		leaveEditor: () => void,
		summarizeForAuthor: () => Promise<string | undefined>,
	) {
		this.draft = draft;
		this.leaveEditor = leaveEditor;
		this.summarizeForAuthor = summarizeForAuthor;
	}

	get mode() {
		return this.draft.mode;
	}

	get handInLabel() {
		return HANDING_IN[this.draft.mode].label();
	}

	/** Asked once more, as none of it can be taken back from here. */
	async confirmAndHandIn() {
		const { mode } = this.draft;
		const { changed, name, changedOtherTools } = await this.draft.readDraft();
		const isHandedIn = changed || mode === 'tryingRequest';
		if (!isHandedIn && changedOtherTools.length === 0)
			return this.leaveEditor();
		const handingIn = isHandedIn ? HANDING_IN[mode] : HANDING_IN_OTHER_TOOLS;
		const asked = [
			handingIn.confirm(),
			...changedOtherToolsTexts(changedOtherTools),
		];
		// Whoever gets a change request is told what it does in the words of
		// whoever asks: written before the editor goes, which stops its model.
		const isAsked =
			(isHandedIn && mode === 'suggesting') ||
			changedOtherTools.some(({ isAuthor }) => !isAuthor);
		f7.dialog.confirm(asked.join('<br><br>'), escapeHtml(name), async () => {
			if (this.isSummarizing) return;
			this.isSummarizing = true;
			const summary = isAsked ? await this.summarizeForAuthor() : undefined;
			this.isSummarizing = false;
			this.handIn(handingIn, name, summary ?? '');
		});
	}

	async quit() {
		const { changed, name, changedOtherTools } = await this.draft.readDraft();
		if (!changed && changedOtherTools.length === 0) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	// Left first: whatever moves the app while the work runs could take the way
	// back from under it.
	private leaveBeforeHandingInOrDeclining() {
		this.isHandingInOrDeclining = true;
		this.leaveEditor();
	}

	private async handIn(
		{ handIn, failed }: Pick<HandingIn, 'handIn' | 'failed'>,
		name: string,
		summary: string,
	) {
		// A second tap, before the editor is gone.
		if (this.isHandingInOrDeclining) return;
		this.leaveBeforeHandingInOrDeclining();
		// Publishing can take a while after the editor is gone.
		const working = f7.toast
			.create({
				text: m.editor_handing_in({ name: escapeHtml(name) }),
				cssClass: 'handing-in',
			})
			.open();
		const handedIn = await alertOnFailure(failed(), async () => {
			const said = await handIn(this.draft.editorId, name, summary).finally(
				() => working.close(),
			);
			return { said };
		});
		if (!handedIn) return this.reopenEditor();
		if (handedIn.said) toast(handedIn.said);
	}

	private reopenEditor() {
		const { editorId, mode } = this.draft;
		showEditor({ editorId, mode });
	}

	async decline() {
		const { editorId } = this.draft;
		if (this.isHandingInOrDeclining) return;
		this.leaveBeforeHandingInOrDeclining();
		const declined = await doneOrAlert(m.editor_decline_failed(), () =>
			mutate(commands.declineChangeRequest(editorId)),
		);
		if (!declined) return this.reopenEditor();
		toast(m.tool_change_request_declined());
	}
}
