// How editing ends: the draft is handed in, as the editor's mode has it, or
// dropped. Either leaves the editor.
import { f7 } from 'framework7-svelte';

import {
	type EditorMode,
	type Finished,
	type Reach,
	commands,
} from '../bindings';
import { orTellWhy, toast } from '../dialogs';
import { escapeHtml } from '../html';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';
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
	combining: {
		confirm: m.editor_keep_confirm,
		failed: m.editor_finish_failed,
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
	async finish() {
		const { mode } = this.draft;
		const { changed, name, isForEveryone } = await this.draft.now();
		const combines = mode === 'combining';
		// Combined into just what the author has, it is still to be said so.
		if (!changed && !combines && mode !== 'tryingRequest')
			return this.handIn(name);
		// The rules and the name are everyone's: a change of them can only be
		// suggested.
		if (mode === 'suggesting' && !isForEveryone) return this.askForWhom(name);
		if (combines) {
			const [question, reach]: [string, Reach] = isForEveryone
				? [m.editor_suggest_confirm(), 'everyone']
				: [m.editor_keep_confirm(), 'me'];
			f7.dialog.confirm(question, escapeHtml(name), () =>
				this.handIn(name, reach),
			);
			return;
		}
		f7.dialog.confirm(HANDING_IN[mode].confirm(), escapeHtml(name), () =>
			this.handIn(name),
		);
	}

	/** What is done to someone else's tool can be the person's own, at once,
	 * or everyone's, once its author accepts it. */
	private askForWhom(name: string) {
		f7.dialog
			.create({
				title: escapeHtml(name),
				text: m.editor_for_whom(),
				cssClass: 'for-whom',
				verticalButtons: true,
				buttons: [
					{
						text: m.editor_for_me(),
						strong: true,
						onClick: () => this.handIn(name, 'me'),
					},
					{ text: m.editor_suggest(), onClick: () => this.handIn(name) },
					{ text: m.cancel(), color: 'gray' },
				],
			})
			.open();
	}

	/** Leaves without handing anything in; a request being tried is
	 * declined. */
	async quit() {
		if (this.draft.mode === 'tryingRequest') return this.decline();
		const { changed, name } = await this.draft.now();
		if (!changed) return this.leaveEditor();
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

	private async handIn(name: string, reach: Reach = 'everyone') {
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
		const finished = await orTellWhy(HANDING_IN[draft.mode].failed(), () =>
			mutate(commands.finishEditing(draft.editorId, reach)).finally(() =>
				handingIn.close(),
			),
		);
		// null is nothing changed.
		if (finished === undefined) return this.backToTheDraft();
		if (finished) this.tellWhatBecameOfIt(finished, name);
	}

	// The editor was left before the work failed: it opens again on the
	// draft, which nothing dropped, to try again from.
	private backToTheDraft() {
		const { editorId, mode } = this.draft;
		showEditor({ editorId, mode });
	}

	private tellWhatBecameOfIt(finished: Finished, name: string) {
		switch (finished.kind) {
			case 'created':
				return toast(m.editor_created({ name: escapeHtml(name) }), 2500);
			case 'accepted':
				return toast(m.tool_change_request_accepted());
			case 'published':
				return toast(m.tool_edit_published());
			case 'kept':
				return toast(m.tool_edit_kept());
			case 'requested':
				return toast(m.tool_edit_requested());
		}
	}

	private async decline() {
		const { editorId } = this.draft;
		if (this.settled) return;
		this.leaveToSettle();
		const declined = await orTellWhy(m.editor_decline_failed(), async () => {
			await mutate(commands.declineChangeRequest(editorId));
			return true;
		});
		if (!declined) return this.backToTheDraft();
		toast(m.tool_change_request_declined());
	}
}
