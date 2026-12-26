<script lang="ts">
	import { mdiStop } from '@mdi/js';
	import { Link } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';
	import TurningArc from './TurningArc.svelte';
	import type { Conversation } from './conversation.svelte';

	let { conversation }: { conversation: Conversation } = $props();

	const changing = $derived(conversation.running === 'change');
</script>

<!-- Stops the change that runs, in Save's place meanwhile. -->
<Link
	iconOnly
	class={changing ? 'swap working' : 'swap away'}
	inert={!changing}
	onclick={() => conversation.stop()}
	aria-label={m.editor_stop()}
	data-testid="editor-stop"
>
	<MdiIcon path={mdiStop} />
	<TurningArc />
</Link>
