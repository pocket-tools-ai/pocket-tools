import { type CreateQueryResult, createQuery } from '@tanstack/svelte-query';

import {
	type EditorMode,
	type OpenedEditor,
	type ShownDraft,
	commands,
} from '../bindings';
import { mutate, queryClient } from '../queries/client';
import { editorQueries } from '../queries/editor';

export class Draft {
	readonly editorId: string;
	readonly mode: EditorMode;
	/** Null for a tool being created. */
	readonly toolId: string | null;
	private shown: CreateQueryResult<ShownDraft>;

	/** Within a component, as `createQuery` needs. */
	constructor(opened: OpenedEditor) {
		this.editorId = opened.editorId;
		this.mode = opened.mode;
		this.toolId = opened.toolId;
		this.shown = createQuery(() => editorQueries.draft(this.editorId));
	}

	// showEditor reads the draft first, so it is there.
	get name() {
		return this.shown.data?.name ?? '';
	}

	get isBlank() {
		return this.shown.data?.blank ?? this.mode === 'creating';
	}

	get isBroken() {
		return this.shown.data?.broken ?? false;
	}

	/** Changes each time they do; undefined until the app has said. */
	get filesHash() {
		return this.shown.data?.filesHash;
	}

	readDraft() {
		return queryClient.query(editorQueries.draft(this.editorId));
	}

	/** While a change runs, the name is given once it is over. */
	rename(asked: string): Promise<string> {
		return mutate(commands.renameDraft(this.editorId, asked));
	}
}
