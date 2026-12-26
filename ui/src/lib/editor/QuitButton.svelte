<script lang="ts">
	import { mdiClose } from '@mdi/js';
	import { Link } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';
	import type { EditorExit } from './editor-exit';

	let { editorExit, disabled }: { editorExit: EditorExit; disabled: boolean } =
		$props();

	const declines = $derived(editorExit.mode === 'tryingRequest');
</script>

<!-- Quit, or decline a request being tried: always at the bottom left. -->
<Link
	iconOnly
	onclick={() => (declines ? editorExit.decline() : editorExit.quit())}
	{disabled}
	aria-label={declines ? m.editor_decline() : m.editor_close()}
	data-testid={declines ? 'editor-decline' : 'editor-quit'}
	// Back leaves a request being tried without declining it.
	data-back={declines ? undefined : true}
>
	<MdiIcon path={mdiClose} />
</Link>
