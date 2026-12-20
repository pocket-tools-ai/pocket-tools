<script lang="ts">
	import { Message, Messages } from 'framework7-svelte';

	import { m } from '../paraglide/messages.js';
	import WorkingLine from './WorkingLine.svelte';
	import type { Conversation } from './conversation.svelte';

	let {
		conversation,
		begins,
	}: {
		conversation: Conversation;
		/** A new tool, empty yet: the editor asks which tool it will be. */
		begins: boolean;
	} = $props();

	const lines = $derived(conversation.lines);

	let scroller = $state<HTMLElement>();

	// The newest line in sight, as it is said.
	$effect(() => {
		const shown = lines.map(line => line.text).join('\n');
		if (scroller && shown) scroller.scrollTop = scroller.scrollHeight;
	});

	const sameAsBefore = (at: number) => lines[at - 1]?.from === lines[at].from;
	// What is being done now is a line of its own, not one more bubble.
	const sameAsAfter = (at: number) =>
		lines[at + 1]?.from === lines[at].from && !lines[at + 1].awaiting;
</script>

<div
	class="conversation"
	bind:this={scroller}
	aria-live="polite"
	data-testid="editor-conversation"
>
	<Messages init={false}>
		<!-- Until anything is said, what the editor would ask. -->
		{#if lines.length === 0}
			<Message
				type="received"
				text={begins ? m.editor_new_tool_question() : m.editor_hint()}
				first
				last
				tail
			/>
		{/if}
		{#each lines as line, at (line.id)}
			{#if line.awaiting}
				<WorkingLine text={line.text} />
			{:else}
				<Message
					type={line.from === 'person' ? 'sent' : 'received'}
					text={line.text}
					first={!sameAsBefore(at)}
					last={!sameAsAfter(at)}
					tail={!sameAsAfter(at)}
					data-testid={line.from === 'person'
						? 'editor-person-line'
						: 'editor-agent-line'}
				/>
			{/if}
		{/each}
	</Messages>
</div>

<style>
	/* Only the last of what was said shows: the tool is what matters here,
	   and the rest is a scroll up. */
	.conversation {
		flex: 1;
		min-width: 0;
		height: 88px;
		display: flex;
		flex-direction: column;
		overflow-y: auto;
		overscroll-behavior: contain;
		/* Out to the dock's edges, so its scrollbar is at the screen's. */
		margin: 0 -16px;
		padding: 0 8px 8px;
		/* What scrolls away fades instead of being cut. */
		mask-image: linear-gradient(transparent, #000 12px);
	}

	/* On the dock's own ground, which iOS's messages would paint white. */
	.conversation :global(.messages) {
		background: none;
		min-height: 0;
		padding: 0;
	}

	/* The last bubble sits on the bar, not 16px above it. */
	.conversation :global(.message:last-child) {
		margin-bottom: 0;
	}

	/* The editor's words on the page's dark ground: on the tinted one they
	   would fade into it. */
	.conversation :global(.message-received .message-bubble) {
		background: var(--f7-page-bg-color);
	}
</style>
