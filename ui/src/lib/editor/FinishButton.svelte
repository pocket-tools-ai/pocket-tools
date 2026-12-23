<script lang="ts">
	import { mdiCheck, mdiContentSave } from '@mdi/js';
	import { Link } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import type { EditorMode } from '../bindings';
	import { m } from '../paraglide/messages.js';
	import type { Finishing } from './finishing';

	let {
		finishing,
		disabled,
		away = false,
	}: {
		finishing: Finishing;
		disabled: boolean;
		/** Out of the way of the bar's other buttons. */
		away?: boolean;
	} = $props();

	const LABELS: Record<EditorMode, () => string> = {
		creating: m.editor_save,
		editing: m.editor_save,
		suggesting: m.editor_save,
		combining: m.editor_save,
		tryingRequest: m.editor_accept,
	};

	const accepts = $derived(finishing.mode === 'tryingRequest');
</script>

<!-- Save or accept: always at the bottom right. -->
<Link
	iconOnly
	class={away ? 'save swap away' : 'save swap'}
	inert={away}
	onclick={() => finishing.finish()}
	{disabled}
	aria-label={LABELS[finishing.mode]()}
	data-testid={accepts ? 'editor-accept' : 'editor-done'}
>
	<!-- Accepting a request is not saving one's own work. -->
	<MdiIcon path={accepts ? mdiCheck : mdiContentSave} />
</Link>
