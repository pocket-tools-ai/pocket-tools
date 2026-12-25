import { f7 } from 'framework7-svelte';

import type { OpenedEditor } from './bindings';
import { queryClient } from './queries/client';
import { editorQueries } from './queries/editor';

/** Once the draft is known: the editor shows it as it is from the start. */
export async function showEditor(opened: OpenedEditor, firstRequest?: string) {
	await queryClient.query(editorQueries.draft(opened.editorId)).catch(error => {
		console.error('Could not read the draft', error);
	});
	f7.views.main.router.navigate(`/editor/${opened.editorId}/`, {
		props: { opened, firstRequest },
	});
}
