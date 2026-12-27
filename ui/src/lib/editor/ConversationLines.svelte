<script lang="ts">
	import { Message, Messages } from 'framework7-svelte';
	import Markdown from 'svelte-exmarkdown';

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
	// What is being done now goes under all that was said, also what was said
	// after it began, as the voice goes on talking while a change runs.
	const said = $derived(lines.filter(line => !line.isWorking));
	const working = $derived(lines.filter(line => line.isWorking));

	let scroller = $state<HTMLElement>();
	// What comes in follows only someone at the bottom: one who scrolled up to
	// read stays there, as the working line changes every few seconds.
	let isAtBottom = true;
	const NEAR_THE_BOTTOM_PX = 24;

	function noteWhereScrolled() {
		if (!scroller) return;
		const { scrollHeight, scrollTop, clientHeight } = scroller;
		isAtBottom = scrollHeight - scrollTop - clientHeight < NEAR_THE_BOTTOM_PX;
	}

	$effect(() => {
		const shown = lines.map(line => line.text).join('\n');
		if (scroller && shown && isAtBottom)
			scroller.scrollTop = scroller.scrollHeight;
	});

	// Their answer comes in as a new bubble, not as the waiting line changed.
	const waited = new Set<string>();
	$effect(() => {
		for (const line of lines) if (line.isWorking) waited.add(line.id);
	});

	const sameAsBefore = (at: number) => said[at - 1]?.from === said[at].from;
	const sameAsAfter = (at: number) => said[at + 1]?.from === said[at].from;
</script>

<div
	class="conversation"
	bind:this={scroller}
	onscroll={noteWhereScrolled}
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
		{#each said as line, at (line.id)}
			<Message
				type={line.from === 'person' ? 'sent' : 'received'}
				first={!sameAsBefore(at)}
				last={!sameAsAfter(at)}
				tail={!sameAsAfter(at)}
				class={waited.has(line.id) ? 'message-appear-from-bottom' : ''}
				data-testid={line.from === 'person'
					? 'editor-person-line'
					: 'editor-agent-line'}
			>
				{#snippet text()}
					<!-- The agents write Markdown; what the person said is shown as said. -->
					{#if line.from === 'person'}
						{line.text}
					{:else}
						<div class="markdown"><Markdown md={line.text} /></div>
					{/if}
				{/snippet}
			</Message>
		{/each}
		{#each working as line (`${line.id}-working`)}
			<WorkingLine text={line.text} />
		{/each}
	</Messages>
</div>

<style>
	.markdown :global(:is(p, ul, ol)) {
		margin: 0 0 0.5em;
	}

	.markdown :global(:is(ul, ol)) {
		padding-inline-start: 1.25em;
	}

	.markdown :global(:last-child) {
		margin-bottom: 0;
	}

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

	/* At the bottom, as a chat is, by a margin rather than justify-content:
	   taller than its room, it still scrolls. */
	.conversation :global(.messages) {
		margin-top: auto;
	}

	/* On the dock's tint they would fade into it. */
	.conversation :global(.message-received .message-bubble) {
		background: var(--f7-page-bg-color);
	}
</style>
