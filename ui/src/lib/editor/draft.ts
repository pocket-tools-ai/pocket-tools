// The draft a tool editor shows, as the app has it.
import { type CreateQueryResult, createQuery } from '@tanstack/svelte-query';

import { backend } from '../backend';
import type { EditorMode, OpenedEditor, ShownDraft } from '../bindings';
import { queryClient } from '../queries/client';
import { editorQueries } from '../queries/editor';

export class Draft {
	readonly editorId: string;
	readonly mode: EditorMode;
	private opened: OpenedEditor;
	private shown: CreateQueryResult<ShownDraft>;

	/** Within a component, which the draft is shown in. */
	constructor(opened: OpenedEditor) {
		this.opened = opened;
		this.editorId = opened.editorId;
		this.mode = opened.mode;
		this.shown = createQuery(() => editorQueries.draft(this.editorId));
	}

	// As it opened until the app has said more.
	get name() {
		return this.shown.data?.name ?? this.opened.name;
	}

	/** A new tool, empty yet: the editor asks which tool it will be. */
	get begins() {
		return this.shown.data?.blank ?? this.mode === 'creating';
	}

	/** What is on show, which shows anew each time it changes; nothing
	 * until the app has said. */
	get files() {
		return this.shown.data?.files;
	}

	/** As the app has it now, for what to do with it. */
	now() {
		return queryClient.query(editorQueries.draft(this.editorId));
	}

	/** Also while a change runs: the name is then given once it is over.
	 * Resolves with the name as it was kept. */
	rename(asked: string): Promise<string> {
		return backend.editor.renameDraft(this.editorId, asked);
	}
}
