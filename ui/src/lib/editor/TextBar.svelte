<script lang="ts">
	import { mdiSend, mdiStop, mdiWaveform } from '@mdi/js';
	import { Link, Messagebar, f7 } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';
	import { useSignal } from '../use-signal';
	import FinishButton from './FinishButton.svelte';
	import QuitButton from './QuitButton.svelte';
	import TurningArc from './TurningArc.svelte';
	import type { Conversation } from './conversation';
	import type { Finishing } from './finishing';

	let {
		conversation,
		finishing,
		busy,
		begins,
		ontalk,
	}: {
		conversation: Conversation;
		finishing: Finishing;
		/** A request runs, or the draft is being handed in. */
		busy: boolean;
		/** A new tool, empty yet: the editor asks which tool it will be. */
		begins: boolean;
		ontalk(): void;
	} = $props();

	const typed = useSignal(() => conversation.typed.value);
	const changing = useSignal(() => conversation.running.value === 'change');
	const typing = $derived($typed.trim() !== '');

	function send() {
		if (!conversation.send()) return;
		// Through Framework7, which also shrinks the box back to one line.
		f7.messagebar.get('.page-current .messagebar')?.clear();
	}
</script>

<Messagebar
	value={$typed}
	placeholder={begins ? m.editor_type_here() : m.editor_placeholder()}
	textareaId="editor-typed"
	resizePage={false}
	onInput={(event: Event) =>
		(conversation.typed.value = (event.target as HTMLTextAreaElement).value)}
	onkeydown={(event: KeyboardEvent) => {
		if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
		event.preventDefault();
		send();
	}}
	data-testid="editor-messagebar"
>
	{#snippet innerStart()}<QuitButton {finishing} disabled={busy} />{/snippet}
	<!-- Back to talking, inside the box at its end as chat apps have it,
	     until something is typed and send takes over. -->
	{#snippet afterArea()}
		{#if !typing}
			<Link
				iconOnly
				class="talk"
				onclick={ontalk}
				aria-label={m.editor_talk()}
				data-testid="editor-talk"
			>
				<MdiIcon path={mdiWaveform} />
			</Link>
		{/if}
	{/snippet}
	<!-- Save, send or stop, whichever is the next step: send once
	     something is typed, stop alone while a change runs. -->
	{#snippet innerEnd()}
		<Link
			iconOnly
			class={typing && !$changing ? 'swap' : 'swap away'}
			inert={!typing || $changing}
			onclick={send}
			disabled={busy}
			aria-label={m.editor_send()}
			data-testid="editor-send"
		>
			<MdiIcon path={mdiSend} />
		</Link>
		<FinishButton {finishing} disabled={busy} away={typing || $changing} />
		<Link
			iconOnly
			class={$changing ? 'swap working' : 'swap away'}
			inert={!$changing}
			onclick={() => conversation.stop()}
			aria-label={m.editor_stop()}
			data-testid="editor-stop"
		>
			<MdiIcon path={mdiStop} />
			<TurningArc />
		</Link>
	{/snippet}
</Messagebar>
