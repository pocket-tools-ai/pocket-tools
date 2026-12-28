<script lang="ts">
	import { mdiStop } from '@mdi/js';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';
	import type { Conversation } from './conversation.svelte';

	let { conversation }: { conversation: Conversation } = $props();
</script>

<button
	type="button"
	class="stop"
	onclick={() => conversation.stop()}
	data-testid="editor-stop"
>
	<MdiIcon path={mdiStop} />
	{m.editor_stop()}
</button>

<style>
	.stop {
		flex: none;
		display: flex;
		align-items: center;
		gap: 4px;
		/* Framework7 stretches every button across its row. */
		width: auto;
		height: 36px;
		padding: 0 14px 0 10px;
		border: 0;
		border-radius: 18px;
		background: color-mix(in srgb, var(--f7-text-color) 12%, transparent);
		color: var(--f7-text-color);
		font: inherit;
		font-size: 15px;
		font-weight: 600;
		cursor: pointer;
		position: relative;
	}

	/* As easy to touch as the bar's buttons. */
	.stop::after {
		content: '';
		position: absolute;
		inset: -6px 0;
	}

	.stop :global(svg) {
		width: 20px;
		height: 20px;
	}
</style>
