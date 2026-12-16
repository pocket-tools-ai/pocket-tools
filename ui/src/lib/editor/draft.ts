// The draft a tool editor shows: what it is called, and how far it is from
// what the editor opened on.
import { type Signal, signal } from 'signalium';

import { backend } from '../backend';
import type { Change, EditorMode, OpenedEditor } from '../bindings';

export class Draft {
	readonly editorId: string;
	readonly mode: EditorMode;
	name: Signal<string>;
	/** How many times it became other than it was: each is shown anew. */
	timesChanged = signal(0);
	/** The coding agent changed it: a new tool is no longer blank. */
	built = signal(false);

	constructor(opened: OpenedEditor) {
		this.editorId = opened.editorId;
		this.mode = opened.mode;
		this.name = signal(opened.name);
	}

	get changed() {
		return this.timesChanged.value > 0;
	}

	/** A new tool, empty yet: the editor asks which tool it will be. */
	get begins() {
		return this.mode === 'creating' && !this.built.value;
	}

	took(change: Change) {
		if (!change.changed) return;
		this.built.value = true;
		this.name.value = change.name || this.name.value;
		this.timesChanged.value++;
	}

	/** Also while a change runs: the name is then given once it is over.
	 * Resolves with the name as it was kept. */
	async rename(asked: string): Promise<string> {
		const kept = await backend.editor.renameDraft(this.editorId, asked);
		this.name.value = kept;
		this.timesChanged.value++;
		return kept;
	}
}
