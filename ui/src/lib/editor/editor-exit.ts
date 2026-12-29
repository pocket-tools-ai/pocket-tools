import { f7 } from 'framework7-svelte';

import { type EditorMode, type ShownDraft, commands } from '../bindings';
import { alertOnFailure, doneOrAlert, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';
import { showEditor } from '../show-editor';
import { showToolAsItRuns } from '../show-tool';
import type { Summarized } from './conversation.svelte';
import type { Draft } from './draft';
import { type MergeSaveOutcome, whatSavingTheMergeDoes } from './merge-hand-in';
import { NO_WORDING, type RequestWording } from './request-wording';

interface HandInWork {
	/** Gives what to say once it is done, if anything. */
	handIn: (
		editorId: string,
		name: string,
		wording: RequestWording,
	) => Promise<string | undefined>;
	failed: () => string;
}

interface HandInButton extends HandInWork {
	label: () => string;
	confirm: () => string;
}

const PROPOSING: HandInButton = {
	label: m.editor_suggest,
	confirm: m.editor_suggest_confirm,
	async handIn(editorId, _, { title, summary }) {
		await mutate(commands.createChangeRequest(editorId, title, summary));
		return m.tool_edit_requested();
	},
	failed: m.editor_send_failed,
};

const CUSTOMIZING: HandInWork = {
	async handIn(editorId) {
		await mutate(commands.customizeTool(editorId));
		return m.tool_edit_customized();
	},
	failed: m.editor_finish_failed,
};

/** The person's customization too, as long as the rules stay the same. */
const CUSTOMIZING_AND_PROPOSING: HandInWork = {
	async handIn(editorId, _, { title, summary }) {
		await mutate(commands.createChangeRequest(editorId, title, summary));
		return m.tool_edit_customized_and_requested();
	},
	failed: m.editor_send_failed,
};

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
	customizing: { ...PROPOSING, label: m.editor_save },
	mergingCustomization: {
		...CUSTOMIZING,
		label: m.editor_save,
		confirm: m.editor_merge_confirm,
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
};

const SAVING_THE_MERGE: Record<
	MergeSaveOutcome,
	{ handingIn: HandInWork; confirm: () => string; isProposed: boolean }
> = {
	authorsVersion: {
		handingIn: {
			async handIn(editorId) {
				await mutate(commands.customizeTool(editorId));
				return m.tool_edit_back_to_authors();
			},
			failed: m.editor_finish_failed,
		},
		confirm: m.editor_merge_authors_confirm,
		isProposed: false,
	},
	proposedInstead: {
		handingIn: PROPOSING,
		confirm: m.editor_merge_rules_confirm,
		isProposed: true,
	},
	customizedAndProposed: {
		handingIn: CUSTOMIZING_AND_PROPOSING,
		confirm: m.editor_merge_and_send_confirm,
		isProposed: true,
	},
	customized: {
		handingIn: CUSTOMIZING,
		confirm: m.editor_merge_confirm,
		isProposed: false,
	},
};

export class EditorExit {
	/** Then leaving must not drop the draft. */
	isHandingInOrDeclining = false;
	private draft: Draft;
	private leaveEditor: () => void;
	private summarizeForAuthor: () => Promise<Summarized>;
	/** Where the tool opens once a merge is saved, as a link or a notification
	 * asked. */
	private routeAfterMerge: string | undefined;
	/** The summary is being written, and a second tap would ask twice. */
	private isSummarizing = false;

	constructor(
		draft: Draft,
		leaveEditor: () => void,
		summarizeForAuthor: () => Promise<Summarized>,
		routeAfterMerge?: string,
	) {
		this.draft = draft;
		this.leaveEditor = leaveEditor;
		this.summarizeForAuthor = summarizeForAuthor;
		this.routeAfterMerge = routeAfterMerge;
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
		const shown = await this.draft.readDraft();
		const { changed, name, changesRules } = shown;
		// Merged into just the author's version, it is still to be kept so.
		if (mode === 'mergingCustomization') return this.confirmMerge(shown);
		if (!changed && mode !== 'tryingRequest') return this.leaveEditor();
		if (mode === 'customizing' && !changesRules) return this.askForWhom(shown);
		const handingIn = HANDING_IN[mode];
		// Whoever gets a change request is told what it does in the words of
		// whoever asks: written before the editor goes, which stops its model.
		const isProposed = mode === 'customizing';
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

	/** Changes to someone else's tool run for the person at once either way. */
	private askForWhom({
		name,
		replacesCustomizationFromAnotherDevice,
	}: ShownDraft) {
		const replaces = replacesCustomizationFromAnotherDevice
			? [m.editor_replaces_other_device()]
			: [];
		f7.dialog
			.create({
				title: escapeHtml(name),
				text: [m.editor_for_whom(), ...replaces].join('<br><br>'),
				cssClass: 'for-whom',
				verticalButtons: true,
				buttons: [
					{
						text: m.editor_suggest(),
						strong: true,
						onClick: () =>
							this.summarizeAndHandIn(CUSTOMIZING_AND_PROPOSING, name, true),
					},
					{
						text: m.editor_for_me(),
						onClick: () => this.summarizeAndHandIn(CUSTOMIZING, name, false),
					},
					{ text: m.cancel(), color: 'gray' },
				],
			})
			.open();
	}

	/** The customization's proposals still waiting are replaced by the merged
	 * result. Then the tool opens. */
	private confirmMerge(shown: ShownDraft) {
		const { toolId } = this.draft;
		const { name } = shown;
		if (!shown.customizationIsMerged)
			return f7.dialog.alert(m.editor_merge_not_merged(), escapeHtml(name));
		const saving = SAVING_THE_MERGE[whatSavingTheMergeDoes(shown)];
		const route = this.routeAfterMerge;
		f7.dialog.confirm(saving.confirm(), escapeHtml(name), () =>
			this.summarizeAndHandIn(saving.handingIn, name, saving.isProposed, () => {
				if (toolId) showToolAsItRuns(toolId, route);
			}),
		);
	}

	async quit() {
		const { changed, name } = await this.draft.readDraft();
		if (!changed) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	private async summarizeAndHandIn(
		handingIn: HandInWork,
		name: string,
		isProposed: boolean,
		then?: () => void,
	) {
		if (this.isSummarizing) return;
		this.isSummarizing = true;
		const summarized: Summarized = isProposed
			? await this.summarizeForAuthor()
			: NO_WORDING;
		this.isSummarizing = false;
		// Stopped, the person wants to stay.
		if (summarized === 'stopped') return;
		this.handIn(handingIn, name, summarized, then);
	}

	// Left first: whatever moves the app while the work runs could take the way
	// back from under it.
	private leaveBeforeHandingInOrDeclining() {
		this.isHandingInOrDeclining = true;
		this.leaveEditor();
	}

	private async handIn(
		{ handIn, failed }: HandInWork,
		name: string,
		wording: RequestWording,
		then?: () => void,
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
		then?.();
	}

	private reopenEditor() {
		const { editorId, mode, toolId } = this.draft;
		showEditor({ editorId, mode, toolId }, undefined, {
			routeAfterMerge: this.routeAfterMerge,
		});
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
