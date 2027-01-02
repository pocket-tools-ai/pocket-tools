import { f7 } from 'framework7-svelte';

import { type EditorMode, commands } from '../bindings';
import { alertOnFailure, doneOrAlert, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';
import { showEditor } from '../show-editor';
import type { Summarized } from './conversation.svelte';
import type { Draft } from './draft';
import { NO_WORDING, type RequestWording } from './request-wording';

interface HandInButton {
	label: () => string;
	confirm: () => string;
	/** Gives what to say once it is done, if anything. */
	handIn: (
		editorId: string,
		name: string,
		wording: RequestWording,
	) => Promise<string | undefined>;
	failed: () => string;
}

const HANDING_IN: Record<EditorMode, HandInButton> = {
	creating: {
		label: m.editor_save,
		confirm: m.editor_create_confirm,
		async handIn(editorId, name) {
			await mutate(commands.createTool(editorId));
			return m.editor_created({ name: escapeHtml(name) });
		},
		failed: m.editor_finish_failed,
	},
	editing: {
		label: m.editor_save,
		confirm: m.editor_save_confirm,
		async handIn(editorId) {
			await mutate(commands.publishNewVersion(editorId));
			return m.tool_edit_published();
		},
		failed: m.editor_finish_failed,
	},
	proposing: {
		label: m.editor_suggest,
		confirm: m.editor_suggest_confirm,
		async handIn(editorId, _, { title, summary }) {
			await mutate(commands.createChangeRequest(editorId, title, summary));
			return m.tool_edit_requested();
		},
		failed: m.editor_send_failed,
	},
	tryingRequest: {
		label: m.editor_accept,
		confirm: m.editor_accept_confirm,
		async handIn(editorId) {
			await mutate(commands.acceptChangeRequest(editorId));
			return m.tool_change_request_accepted();
		},
		failed: m.editor_accept_failed,
	},
	merging: {
		label: m.editor_save,
		confirm: m.editor_merge_confirm,
		async handIn(editorId) {
			await mutate(commands.publishMerge(editorId));
			return m.editor_merged();
		},
		failed: m.editor_finish_failed,
	},
};

export class EditorExit {
	/** Then leaving must not drop the draft. */
	isHandingInOrDeclining = false;
	private draft: Draft;
	private leaveEditor: () => void;
	private summarizeForAuthor: () => Promise<Summarized>;
	/** The summary is being written, and a second tap would ask twice. */
	private isSummarizing = false;

	constructor(
		draft: Draft,
		leaveEditor: () => void,
		summarizeForAuthor: () => Promise<Summarized>,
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
		const { changed, name } = await this.draft.readDraft();
		// Merged, it may be as this device had it, and there is still to say so.
		const isOfTwo = mode === 'tryingRequest' || mode === 'merging';
		if (!changed && !isOfTwo) return this.leaveEditor();
		const handingIn = HANDING_IN[mode];
		// Whoever gets a change request is told what it does in the words of
		// whoever asks: written before the editor goes, which stops its model.
		const isProposed = mode === 'proposing';
		const handIn = () => this.summarizeAndHandIn(handingIn, name, isProposed);
		if (!isProposed)
			return f7.dialog.confirm(handingIn.confirm(), escapeHtml(name), handIn);
		f7.dialog
			.create({
				title: escapeHtml(name),
				text: handingIn.confirm(),
				buttons: [
					{ text: m.cancel() },
					{ text: m.editor_send_proposal(), strong: true, onClick: handIn },
				],
				destroyOnClose: true,
			})
			.open();
	}

	async quit() {
		const { changed, name } = await this.draft.readDraft();
		if (!changed) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	private async summarizeAndHandIn(
		handingIn: HandInButton,
		name: string,
		isProposed: boolean,
	) {
		if (this.isSummarizing) return;
		this.isSummarizing = true;
		const summarized: Summarized = isProposed
			? await this.summarizeForAuthor()
			: NO_WORDING;
		this.isSummarizing = false;
		// Stopped, the person wants to stay.
		if (summarized === 'stopped') return;
		this.handIn(handingIn, name, summarized);
	}

	// Left first: whatever moves the app while the work runs could take the way
	// back from under it.
	private leaveBeforeHandingInOrDeclining() {
		this.isHandingInOrDeclining = true;
		this.leaveEditor();
	}

	private async handIn(
		{ handIn, failed }: HandInButton,
		name: string,
		wording: RequestWording,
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
			const said = await handIn(this.draft.editorId, name, wording).finally(
				() => working.close(),
			);
			return { said };
		});
		if (!handedIn) return this.reopenEditor();
		if (handedIn.said) toast(handedIn.said);
	}

	private reopenEditor() {
		const { editorId, mode, toolId } = this.draft;
		showEditor({ editorId, mode, toolId });
	}

	/** Asked once more: it can't be taken back. */
	async decline() {
		const { name } = await this.draft.readDraft();
		f7.dialog.confirm(m.editor_decline_confirm(), escapeHtml(name), () =>
			this.declineConfirmed(),
		);
	}

	private async declineConfirmed() {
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
