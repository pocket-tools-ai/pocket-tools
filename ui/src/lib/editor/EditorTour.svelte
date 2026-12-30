<script lang="ts">
	import { Button } from 'framework7-svelte';

	import LiftedHint from '../LiftedHint.svelte';
	import { m } from '../paraglide/messages.js';

	let {
		hasMetEditor,
		isProposing,
		onend,
	}: {
		/** Then only what is different in someone else's tool is told. */
		hasMetEditor: boolean;
		/** The tool is someone else's. */
		isProposing: boolean;
		onend(): void;
	} = $props();

	interface Stop {
		/** The button it is about. The greeting is about none. */
		button?: string;
		text: () => string;
	}

	const EDITOR_STOPS: Stop[] = [
		{ text: m.editor_tour_greeting },
		{ button: 'editor-quit', text: m.editor_tour_quit },
		{ button: 'editor-pause', text: m.editor_tour_pause },
		{ button: 'editor-end-talk', text: m.editor_tour_type },
	];
	const stops = $derived<Stop[]>([
		...(hasMetEditor ? [] : EDITOR_STOPS),
		{
			button: 'editor-hand-in',
			text: isProposing ? m.editor_tour_propose : m.editor_tour_save,
		},
	]);

	let at = $state(0);
	const stop = $derived(stops[at]);
	const isLast = $derived(at === stops.length - 1);

	function goOn() {
		if (isLast) onend();
		else at += 1;
	}
</script>

<!-- The first time in the editor, before it begins to listen: over the editor
     itself, one button after the other. -->
<div
	class="tour"
	role="dialog"
	aria-modal="true"
	aria-labelledby="editor-tour-text"
	data-testid="editor-tour"
>
	<LiftedHint about={stop.button}>
		{#snippet card()}
			<div class="stop">
				<p id="editor-tour-text" aria-live="polite">{stop.text()}</p>
				<div class="row">
					<span class="count">
						{#if stops.length > 1}{at + 1}/{stops.length}{/if}
					</span>
					<Button fill round onClick={goOn} data-testid="editor-tour-next">
						{isLast
							? hasMetEditor
								? m.ok()
								: m.editor_tour_start()
							: m.welcome_next()}
					</Button>
				</div>
			</div>
		{/snippet}
	</LiftedHint>
</div>

<style>
	/* Over all of the editor, so no tap reaches it meanwhile. */
	.tour {
		position: absolute;
		inset: 0;
		z-index: 10;
	}

	/* Of one width at every stop, on whatever screen. */
	.stop {
		width: 304px;
		max-width: 100%;
	}

	p {
		font-size: 18px;
		line-height: 1.4;
	}

	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-top: 14px;
	}

	.row > :global(.button) {
		width: auto;
		min-width: 112px;
	}

	.count {
		font-size: 14px;
		opacity: 0.7;
	}
</style>
