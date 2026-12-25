// How editing ends: the draft is handed in, as the editor's mode has it, or
// dropped. Either leaves the editor.
import { f7 } from 'framework7-svelte';

import {
	type ChangedToolInfo,
	type EditorMode,
	type Finished,
	commands,
} from '../bindings';
import { alertOnFailure, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import { mutate } from '../queries/client';
import { showEditor } from '../show-editor';
import type { Draft } from './draft';

const FINISH_TEXTS: Record<
	EditorMode,
	{ confirm: () => string; failed: () => string }
> = {
	creating: {
		confirm: m.editor_create_confirm,
		failed: m.editor_finish_failed,
	},
	editing: {
		confirm: m.editor_save_confirm,
		failed: m.editor_finish_failed,
	},
	suggesting: {
		confirm: m.editor_suggest_confirm,
		failed: m.editor_send_failed,
	},
	tryingRequest: {
		confirm: m.editor_accept_confirm,
		failed: m.editor_accept_failed,
	},
};

/** What the person is told of the other tools that change with this one. */
function changedToolsTexts(changedTools: ChangedToolInfo[]): string[] {
	const names = (tools: ChangedToolInfo[]) =>
		escapeHtml(
			new Intl.ListFormat(getLocale()).format(tools.map(({ name }) => name)),
		);
	const mine = changedTools.filter(({ isMine }) => isMine);
	const theirs = changedTools.filter(({ isMine }) => !isMine);
	return [
		...(mine.length ? [m.editor_also_changes({ names: names(mine) })] : []),
		...(theirs.length
			? [m.editor_also_suggests({ names: names(theirs) })]
			: []),
	];
}

export class Finishing {
	/** The draft is being handed in or declined: leaving does not drop it,
	 * what hands it in does. */
	settled = false;
	private draft: Draft;
	private leaveEditor: () => void;

	constructor(draft: Draft, leaveEditor: () => void) {
		this.draft = draft;
		this.leaveEditor = leaveEditor;
	}

	get mode() {
		return this.draft.mode;
	}

	/** Saving, sending a suggestion and accepting a request are asked once
	 * more: none of them can be taken back from here. */
	async finish() {
		const { mode } = this.draft;
		const { changed, name, changedTools } = await this.draft.now();
		const isHandedIn = changed || mode === 'tryingRequest';
		if (!isHandedIn && changedTools.length === 0) return this.handIn(name);
		const asked = [
			isHandedIn
				? FINISH_TEXTS[mode].confirm()
				: m.editor_save_other_tools_confirm(),
			...changedToolsTexts(changedTools),
		];
		f7.dialog.confirm(asked.join('<br><br>'), escapeHtml(name), () =>
			this.handIn(name),
		);
	}

	/** Leaves without handing anything in; a request being tried is
	 * declined. */
	async quit() {
		if (this.draft.mode === 'tryingRequest') return this.decline();
		const { changed, name, changedTools } = await this.draft.now();
		if (!changed && changedTools.length === 0) return this.leaveEditor();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			this.leaveEditor(),
		);
	}

	// The editor is left first and the work done after: whatever moves the
	// app while it runs could otherwise take the way back from under it.
	private leaveToSettle() {
		this.settled = true;
		this.leaveEditor();
	}

	private async handIn(name: string) {
		const { draft } = this;
		// A second tap, before the editor is gone.
		if (this.settled) return;
		this.leaveToSettle();
		// Publishing can take a while after the editor is gone: it shows,
		// until what became of it does.
		const handingIn = f7.toast
			.create({
				text: m.editor_handing_in({ name: escapeHtml(name) }),
				cssClass: 'handing-in',
			})
			.open();
		const finished = await alertOnFailure(
			FINISH_TEXTS[draft.mode].failed(),
			() =>
				mutate(commands.finishEditing(draft.editorId)).finally(() =>
					handingIn.close(),
				),
		);
		// null is nothing changed.
		if (finished === undefined) return this.backToTheDraft();
		if (finished) this.toastOutcome(finished, name);
	}

	// The editor was left before the work failed: it opens again on the
	// draft, which nothing dropped, to try again from.
	private backToTheDraft() {
		const { editorId, mode } = this.draft;
		showEditor({ editorId, mode });
	}

	private toastOutcome(finished: Finished, name: string) {
		switch (finished.kind) {
			case 'created':
				return toast(m.editor_created({ name: escapeHtml(name) }), 2500);
			case 'accepted':
				return toast(m.tool_change_request_accepted());
			case 'published':
				return toast(m.tool_edit_published());
			case 'requested':
				return toast(m.tool_edit_requested());
		}
	}

	private async decline() {
		const { editorId } = this.draft;
		if (this.settled) return;
		this.leaveToSettle();
		const declined = await alertOnFailure(
			m.editor_decline_failed(),
			async () => {
				await mutate(commands.declineChangeRequest(editorId));
				return true;
			},
		);
		if (!declined) return this.backToTheDraft();
		toast(m.tool_change_request_declined());
	}
}
