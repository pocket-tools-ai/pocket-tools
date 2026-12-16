// How editing ends: the draft is handed in, as the editor's mode has it, or
// dropped. Either leaves the editor.
import { f7 } from 'framework7-svelte';

import { backend } from '../backend';
import type { EditorMode, Finished } from '../bindings';
import { orTellWhy, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { showEditor } from '../show-editor';
import type { Draft } from './draft';

const HANDING_IN: Record<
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
	finish() {
		const { draft } = this;
		if (!draft.changed && draft.mode !== 'tryingRequest') return this.handIn();
		f7.dialog.confirm(
			HANDING_IN[draft.mode].confirm(),
			escapeHtml(draft.name.value),
			() => this.handIn(),
		);
	}

	/** Leaves without handing anything in; a request being tried is
	 * declined. */
	quit() {
		const { draft } = this;
		if (draft.mode === 'tryingRequest') return this.decline();
		if (!draft.changed) return this.leaveEditor();
		f7.dialog.confirm(
			m.editor_discard_confirm(),
			escapeHtml(draft.name.value),
			() => this.leaveEditor(),
		);
	}

	// The editor is left first and the work done after: whatever moves the
	// app while it runs could otherwise take the way back from under it.
	private leaveToSettle() {
		this.settled = true;
		this.leaveEditor();
	}

	private async handIn() {
		const { draft } = this;
		// A second tap, before the editor is gone.
		if (this.settled) return;
		this.leaveToSettle();
		// Publishing can take a while after the editor is gone: it shows,
		// until what became of it does.
		const handingIn = f7.toast
			.create({
				text: m.editor_handing_in({ name: escapeHtml(draft.name.value) }),
				cssClass: 'handing-in',
			})
			.open();
		const finished = await orTellWhy(HANDING_IN[draft.mode].failed(), () =>
			backend.editor.finish(draft.editorId).finally(() => handingIn.close()),
		);
		// null is nothing changed.
		if (finished === undefined) return this.backToTheDraft();
		if (finished) this.tellWhatBecameOfIt(finished);
	}

	// The editor was left before the work failed: it opens again on the
	// draft, which nothing dropped, to try again from.
	private backToTheDraft() {
		const { editorId, mode, name } = this.draft;
		showEditor({ editorId, mode, name: name.value });
	}

	private tellWhatBecameOfIt(finished: Finished) {
		switch (finished.kind) {
			case 'created':
				return toast(
					m.editor_created({ name: escapeHtml(this.draft.name.value) }),
					2500,
				);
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
		const declined = await orTellWhy(m.editor_decline_failed(), async () => {
			await backend.editor.declineChangeRequest(editorId);
			return true;
		});
		if (!declined) return this.backToTheDraft();
		toast(m.tool_change_request_declined());
	}
}
