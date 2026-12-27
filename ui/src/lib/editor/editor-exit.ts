import { f7 } from 'framework7-svelte';

import {
	type ChangedToolInfo,
	type EditorMode,
	type ShownDraft,
	commands,
} from '../bindings';
import { alertOnFailure, doneOrAlert, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate, queryClient } from '../queries/client';
import { toolQueries } from '../queries/tools';
import { showEditor } from '../show-editor';
import { showToolAsItRuns } from '../show-tool';
import type { Summarized } from './conversation.svelte';
import type { Draft } from './draft';
import { type MergeSaved, whatSavingTheMergeDoes } from './merge-hand-in';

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

type HandingInAs = Omit<HandingIn, 'label' | 'confirm'>;

const PROPOSING: HandingIn = {
	label: m.editor_suggest,
	confirm: m.editor_suggest_confirm,
	async handIn(editorId, _, summary) {
		await mutate(commands.createChangeRequest(editorId, summary));
		return m.tool_edit_requested();
	},
	failed: m.editor_send_failed,
};

const CUSTOMIZING: HandingInAs = {
	async handIn(editorId) {
		await mutate(commands.customizeTool(editorId));
		return m.tool_edit_customized();
	},
	failed: m.editor_finish_failed,
};

/** The person's customization too, as long as the rules stay the same. */
const CUSTOMIZING_AND_PROPOSING: HandingInAs = {
	async handIn(editorId, _, summary) {
		await mutate(commands.createChangeRequest(editorId, summary));
		return m.tool_edit_customized_and_requested();
	},
	failed: m.editor_send_failed,
};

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
	customizing: { ...PROPOSING, label: m.editor_save },
	mergingCustomization: {
		...CUSTOMIZING,
		label: m.editor_save,
		confirm: m.editor_merge_confirm,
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

const SAVING_THE_MERGE: Record<
	MergeSaved,
	{ handingIn: HandingInAs; confirm: () => string; isProposed: boolean }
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
	{ isProposed = true } = {},
): string[] {
	const names = (tools: ChangedToolInfo[]) =>
		escapeHtml(
			new Intl.ListFormat(getLocale()).format(tools.map(({ name }) => name)),
		);
	const mine = changedOtherTools.filter(({ isAuthor }) => isAuthor);
	const theirs = changedOtherTools.filter(({ isAuthor }) => !isAuthor);
	return [
		...(mine.length ? [m.editor_also_changes({ names: names(mine) })] : []),
		...(theirs.length && isProposed
			? [m.editor_also_suggests({ names: names(theirs) })]
			: []),
	];
}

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
		const { changed, name, changedOtherTools, changesRules } = shown;
		// Merged into just the author's version, it is still to be kept so.
		if (mode === 'mergingCustomization') return this.confirmMerge(shown);
		const isHandedIn = changed || mode === 'tryingRequest';
		if (!isHandedIn && changedOtherTools.length === 0)
			return this.leaveEditor();
		if (isHandedIn && mode === 'customizing' && !changesRules)
			return this.askForWhom(shown);
		const handingIn = isHandedIn ? HANDING_IN[mode] : HANDING_IN_OTHER_TOOLS;
		const asked = [
			handingIn.confirm(),
			...changedOtherToolsTexts(changedOtherTools),
		];
		// Whoever gets a change request is told what it does in the words of
		// whoever asks: written before the editor goes, which stops its model.
		const isProposed =
			(isHandedIn && mode === 'customizing') ||
			changedOtherTools.some(({ isAuthor }) => !isAuthor);
		f7.dialog.confirm(asked.join('<br><br>'), escapeHtml(name), () =>
			this.summarizeAndHandIn(handingIn, name, isProposed),
		);
	}

	/** Changes to someone else's tool run for the person at once either way. */
	private askForWhom({
		name,
		changedOtherTools,
		replacesCustomizationFromAnotherDevice,
	}: ShownDraft) {
		const also = changedOtherToolsTexts(changedOtherTools, {
			isProposed: false,
		});
		const replaces = replacesCustomizationFromAnotherDevice
			? [m.editor_replaces_other_device()]
			: [];
		f7.dialog
			.create({
				title: escapeHtml(name),
				text: [m.editor_for_whom(), ...also, ...replaces].join('<br><br>'),
				cssClass: 'for-whom',
				verticalButtons: true,
				buttons: [
					{
						text: m.editor_for_me(),
						strong: true,
						onClick: () => this.summarizeAndHandIn(CUSTOMIZING, name, false),
					},
					{
						text: m.editor_suggest(),
						onClick: () =>
							this.summarizeAndHandIn(CUSTOMIZING_AND_PROPOSING, name, true),
					},
					{ text: m.cancel(), color: 'gray' },
				],
			})
			.open();
	}

	/** A proposal still waiting is replaced by the merged result. Then the tool
	 * opens. */
	private async confirmMerge(shown: ShownDraft) {
		const { toolId } = this.draft;
		const { name } = shown;
		if (!shown.customizationIsMerged)
			return f7.dialog.alert(m.editor_merge_not_merged(), escapeHtml(name));
		const mine = toolId
			? await queryClient
					.query(toolQueries.myChangeRequests(toolId))
					.catch(() => [])
			: [];
		const hasWaitingProposal = mine.some(({ state }) => state === 'waiting');
		const saving =
			SAVING_THE_MERGE[whatSavingTheMergeDoes(shown, hasWaitingProposal)];
		const route = this.routeAfterMerge;
		f7.dialog.confirm(saving.confirm(), escapeHtml(name), () =>
			this.summarizeAndHandIn(saving.handingIn, name, saving.isProposed, () => {
				if (toolId) showToolAsItRuns(toolId, route);
			}),
		);
	}

	async quit() {
		const { changed, name, changedOtherTools } = await this.draft.readDraft();
		if (!changed && changedOtherTools.length === 0) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	private async summarizeAndHandIn(
		handingIn: HandingInAs,
		name: string,
		isProposed: boolean,
		then?: () => void,
	) {
		if (this.isSummarizing) return;
		this.isSummarizing = true;
		const summarized: Summarized = isProposed
			? await this.summarizeForAuthor()
			: {};
		this.isSummarizing = false;
		// Stopped, the person wants to stay.
		if (summarized === 'stopped') return;
		this.handIn(handingIn, name, summarized.summary ?? '', then);
	}

	// Left first: whatever moves the app while the work runs could take the way
	// back from under it.
	private leaveBeforeHandingInOrDeclining() {
		this.isHandingInOrDeclining = true;
		this.leaveEditor();
	}

	private async handIn(
		{ handIn, failed }: HandingInAs,
		name: string,
		summary: string,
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
			const said = await handIn(this.draft.editorId, name, summary).finally(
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
