<script lang="ts">
	import { Message, Messages } from 'framework7-svelte';

	import { m } from '../paraglide/messages.js';
	import WorkingLine from './WorkingLine.svelte';
	import type { Conversation } from './conversation.svelte';

	let {
		conversation,
		isBlank,
	}: {
		conversation: Conversation;
		isBlank: boolean;
	} = $props();

	const lines = $derived(conversation.lines);

	let scroller = $state<HTMLElement>();

	$effect(() => {
		const shown = lines.map(line => line.text).join('\n');
		if (scroller && shown) scroller.scrollTop = scroller.scrollHeight;
	});

	// Their answer comes in as a new bubble, not as the waiting line changed.
	const waited = new Set<string>();
	$effect(() => {
		for (const line of lines) if (line.isWorking) waited.add(line.id);
	});

	const sameAsBefore = (at: number) => lines[at - 1]?.from === lines[at].from;
	// The working line is no bubble.
	const sameAsAfter = (at: number) =>
		lines[at + 1]?.from === lines[at].from && !lines[at + 1].isWorking;
</script>

<div
	class="conversation"
	bind:this={scroller}
	aria-live="polite"
	data-testid="editor-conversation"
>
	<Messages init={false}>
		{#if lines.length === 0}
			<Message
				type="received"
				text={isBlank ? m.editor_new_tool_question() : m.editor_hint()}
				first
				last
				tail
			/>
		{/if}
		{#each lines as line, at (line.isWorking ? `${line.id}-working` : line.id)}
			{#if line.isWorking}
				<WorkingLine text={line.text} />
			{:else}
				<Message
					type={line.from === 'person' ? 'sent' : 'received'}
					text={line.text}
					first={!sameAsBefore(at)}
					last={!sameAsAfter(at)}
					tail={!sameAsAfter(at)}
					class={waited.has(line.id) ? 'message-appear-from-bottom' : ''}
					data-testid={line.from === 'person'
						? 'editor-person-line'
						: 'editor-agent-line'}
				/>
			{/if}
		{/each}
	</Messages>
</div>

<style>
	.conversation {
		flex: 1;
		min-width: 0;
		height: 128px;
		display: flex;
		flex-direction: column;
		overflow-y: auto;
		overscroll-behavior: contain;
		/* Out to the dock's edges, so its scrollbar is at the screen's. */
		margin: 0 -16px;
		/* 22px: the 14px of the bar round its buttons, and the 8px below. */
		padding: 22px 8px 8px;
		mask-image: linear-gradient(transparent, #000 22px);
	}

	/* iOS's messages would paint their own ground. */
	.conversation :global(.messages) {
		background: none;
		min-height: 0;
		padding: 0;
		/* A bubble sliding in from below would count as more to scroll, and the
		   conversation would jump. As tall as all it holds, so only that is
		   clipped. */
		flex-shrink: 0;
		overflow: clip;
	}

	.conversation :global(.message:first-child) {
		margin-top: 0;
	}

	.conversation :global(.message:last-child) {
		margin-bottom: 0;
	}

	.conversation :global(.message + .working) {
		padding-top: 12px;
	}

	/* Margins, not centring: taller than its room, it still scrolls. */
	.conversation :global(.messages) {
		margin-block: auto;
	}

	/* On the dock's tint they would fade into it. */
	.conversation :global(.message-received .message-bubble) {
		background: var(--f7-page-bg-color);
	}
</style>
