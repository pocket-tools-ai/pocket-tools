// How editing ends: the draft is handed in, as the editor's mode has it, or
// dropped. Either leaves the editor.
import { f7 } from 'framework7-svelte';

import { type ChangedToolInfo, type EditorMode, commands } from '../bindings';
import { alertOnFailure, doneOrAlert, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate } from '../queries/client';
import { showEditor } from '../show-editor';
import type { Draft } from './draft';

/** What becomes of a draft once the person is done with it. */
interface HandingIn {
	label: () => string;
	/** Asks the person once more. */
	confirm: () => string;
	/** Hands it in, and gives what to say once it is, if anything. */
	handIn: (editorId: string, name: string) => Promise<string | undefined>;
	failed: () => string;
}

const HANDING_IN: Record<EditorMode, HandingIn> = {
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
	suggesting: {
		label: m.editor_suggest,
		confirm: m.editor_suggest_confirm,
		async handIn(editorId) {
			await mutate(commands.createChangeRequest(editorId));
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
};

/** When the draft is as it was, and only other tools changed with it. */
const HANDING_IN_OTHER_TOOLS: Omit<HandingIn, 'label'> = {
	confirm: m.editor_save_other_tools_confirm,
	async handIn(editorId) {
		const saved = await mutate(commands.saveOtherTools(editorId));
		if (saved.length === 0) return undefined;
		return saved.some(({ isAuthor }) => isAuthor)
			? m.tool_edit_published()
			: m.tool_edit_requested();
	},
	failed: m.editor_finish_failed,
};

/** What the person is told of the other tools that change with this one. */
function changedToolsTexts(changedTools: ChangedToolInfo[]): string[] {
	const names = (tools: ChangedToolInfo[]) =>
		escapeHtml(
			new Intl.ListFormat(getLocale()).format(tools.map(({ name }) => name)),
		);
	const mine = changedTools.filter(({ isAuthor }) => isAuthor);
	const theirs = changedTools.filter(({ isAuthor }) => !isAuthor);
	return [
		...(mine.length ? [m.editor_also_changes({ names: names(mine) })] : []),
		...(theirs.length
			? [m.editor_also_suggests({ names: names(theirs) })]
			: []),
	];
}

export class EditorExit {
	/** The draft is being handed in or declined: leaving does not drop it,
	 * what hands it in does. */
	isHandingInOrDeclining = false;
	private draft: Draft;
	private leaveEditor: () => void;

	constructor(draft: Draft, leaveEditor: () => void) {
		this.draft = draft;
		this.leaveEditor = leaveEditor;
	}

	get mode() {
		return this.draft.mode;
	}

	get handInLabel() {
		return HANDING_IN[this.draft.mode].label();
	}

	/** Saving, sending a suggestion and accepting a request are asked once
	 * more: none of them can be taken back from here. With nothing changed
	 * there is nothing to hand in: it only leaves. */
	async confirmAndHandIn() {
		const { mode } = this.draft;
		const { changed, name, changedTools } = await this.draft.readDraft();
		const isHandedIn = changed || mode === 'tryingRequest';
		if (!isHandedIn && changedTools.length === 0) return this.leaveEditor();
		const handingIn = isHandedIn ? HANDING_IN[mode] : HANDING_IN_OTHER_TOOLS;
		const asked = [handingIn.confirm(), ...changedToolsTexts(changedTools)];
		f7.dialog.confirm(asked.join('<br><br>'), escapeHtml(name), () =>
			this.handIn(handingIn, name),
		);
	}

	/** Leaves without handing anything in. */
	async quit() {
		const { changed, name, changedTools } = await this.draft.readDraft();
		if (!changed && changedTools.length === 0) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	// The editor is left first and the work done after: whatever moves the
	// app while it runs could otherwise take the way back from under it.
	private leaveBeforeHandingInOrDeclining() {
		this.isHandingInOrDeclining = true;
		this.leaveEditor();
	}

	private async handIn(
		{ handIn, failed }: Pick<HandingIn, 'handIn' | 'failed'>,
		name: string,
	) {
		// A second tap, before the editor is gone.
		if (this.isHandingInOrDeclining) return;
		this.leaveBeforeHandingInOrDeclining();
		// Publishing can take a while after the editor is gone: it shows,
		// until what became of it does.
		const working = f7.toast
			.create({
				text: m.editor_handing_in({ name: escapeHtml(name) }),
				cssClass: 'handing-in',
			})
			.open();
		const handedIn = await alertOnFailure(failed(), async () => {
			const said = await handIn(this.draft.editorId, name).finally(() =>
				working.close(),
			);
			return { said };
		});
		if (!handedIn) return this.reopenEditor();
		if (handedIn.said) toast(handedIn.said);
	}

	// The editor was left before the work failed: it opens again on the
	// draft, which nothing dropped, to try again from.
	private reopenEditor() {
		const { editorId, mode } = this.draft;
		showEditor({ editorId, mode });
	}

	/** Turns down the request being tried, and leaves. */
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
