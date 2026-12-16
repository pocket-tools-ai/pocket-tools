import { f7 } from 'framework7-svelte';

import type { OpenedEditor } from './bindings';

export function showEditor(opened: OpenedEditor) {
	f7.views.main.router.navigate(`/editor/${opened.editorId}/`, {
		props: { opened },
	});
}
