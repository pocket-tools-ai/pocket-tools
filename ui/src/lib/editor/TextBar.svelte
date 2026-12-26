<script lang="ts">
	import { mdiSend, mdiWaveform } from '@mdi/js';
	import { Link, Messagebar, f7 } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';
	import FinishButton from './FinishButton.svelte';
	import QuitButton from './QuitButton.svelte';
	import StopButton from './StopButton.svelte';
	import type { Conversation } from './conversation.svelte';
	import type { EditorExit } from './editor-exit';

	let {
		conversation,
		editorExit,
		busy,
		isBlank,
		ontalk,
	}: {
		conversation: Conversation;
		editorExit: EditorExit;
		/** A request runs, or the draft is being handed in. */
		busy: boolean;
		/** A new tool, empty yet: the editor asks which tool it will be. */
		isBlank: boolean;
		ontalk(): void;
	} = $props();

	const changing = $derived(conversation.running === 'change');
	const typing = $derived(conversation.typed.trim() !== '');

	function send() {
		if (!conversation.sendTyped()) return;
		// Through Framework7, which also shrinks the box back to one line.
		f7.messagebar.get('.page-current .messagebar')?.clear();
	}
</script>

<Messagebar
	value={conversation.typed}
	placeholder={isBlank ? m.editor_type_here() : m.editor_placeholder()}
	textareaId="editor-typed"
	resizePage={false}
	onInput={(event: Event) =>
		(conversation.typed = (event.target as HTMLTextAreaElement).value)}
	onkeydown={(event: KeyboardEvent) => {
		if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
		event.preventDefault();
		send();
	}}
	data-testid="editor-messagebar"
>
	{#snippet innerStart()}<QuitButton {editorExit} disabled={busy} />{/snippet}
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
			class={typing && !changing ? 'swap' : 'swap away'}
			inert={!typing || changing}
			onclick={send}
			disabled={busy}
			aria-label={m.editor_send()}
			data-testid="editor-send"
		>
			<MdiIcon path={mdiSend} />
		</Link>
		<FinishButton {editorExit} disabled={busy} away={typing || changing} />
		<StopButton {conversation} />
	{/snippet}
</Messagebar>
