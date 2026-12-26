<script lang="ts">
	import { mdiCheck, mdiContentSave } from '@mdi/js';
	import { Link } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import type { EditorExit } from './editor-exit';

	let {
		editorExit,
		disabled,
		away = false,
	}: {
		editorExit: EditorExit;
		disabled: boolean;
		/** Out of the way of the bar's other buttons. */
		away?: boolean;
	} = $props();

	const accepts = $derived(editorExit.mode === 'tryingRequest');
</script>

<!-- Save, suggest or accept: always at the bottom right. -->
<Link
	iconOnly
	class={away ? 'save swap away' : 'save swap'}
	inert={away}
	onclick={() => editorExit.confirmAndHandIn()}
	{disabled}
	aria-label={editorExit.handInLabel}
	data-testid={accepts ? 'editor-accept' : 'editor-hand-in'}
>
	<!-- Accepting a request is not saving one's own work. -->
	<MdiIcon path={accepts ? mdiCheck : mdiContentSave} />
</Link>
