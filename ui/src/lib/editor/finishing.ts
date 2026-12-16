// How editing ends: the draft is handed in, as the editor's mode has it, or
// dropped. Either leaves the editor.
import { f7 } from 'framework7-svelte';
import { signal } from 'signalium';

import { backend } from '../backend';
import type { EditorMode, Finished } from '../bindings';
import { orTellWhy, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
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
	/** Saving or declining runs: the buttons wait for it, with nothing over
	 * the screen. */
	settling = signal(false);
	/** The draft was handed in or declined: the app has dropped it. */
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

	private async settle<T>(
		failedTitle: string,
		work: () => Promise<T>,
	): Promise<T | undefined> {
		this.settling.value = true;
		try {
			return await orTellWhy(failedTitle, work);
		} finally {
			this.settling.value = false;
		}
	}

	private async handIn() {
		const { draft } = this;
		const finished = await this.settle(HANDING_IN[draft.mode].failed(), () =>
			backend.editor.finish(draft.editorId),
		);
		// It failed, and the draft stays to try again; null is nothing changed.
		if (finished === undefined) return;
		this.settled = true;
		this.leaveEditor();
		if (finished) this.tellWhatBecameOfIt(finished);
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
		const declined = await this.settle(m.editor_decline_failed(), async () => {
			await backend.editor.declineChangeRequest(this.draft.editorId);
			return true;
		});
		if (!declined) return;
		this.settled = true;
		this.leaveEditor();
		toast(m.tool_change_request_declined());
	}
}
