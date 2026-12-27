<script lang="ts">
	import { Block, Button, Chip, Sheet } from 'framework7-svelte';
	import { onMount } from 'svelte';

	import type { ChangeRequestInfo } from './bindings';
	import {
		dismissChangeRequest,
		factsOf,
		myRequestStateTag,
		tryOutChangeRequest,
		whenSent,
		withdrawChangeRequest,
	} from './change-requests';
	import { m } from './paraglide/messages.js';
	import type { Tool } from './queries/tools';

	let {
		tool,
		request,
		isSent,
		onclose,
	}: {
		tool: Tool;
		request: ChangeRequestInfo;
		isSent: boolean;
		onclose(): void;
	} = $props();

	let opened = $state(false);

	// Not open from the start, or it would not slide in.
	onMount(() => {
		opened = true;
	});

	const facts = $derived(factsOf(request));

	const action = $derived.by(() => {
		if (!isSent)
			return {
				label: m.change_request_review(),
				act: () => {
					opened = false;
					tryOutChangeRequest(tool.id, request);
				},
			};
		if (request.state === 'waiting')
			return {
				label: m.change_request_withdraw(),
				color: 'red',
				act: async () => {
					if (await withdrawChangeRequest(tool, request)) opened = false;
				},
			};
		return {
			label: m.change_request_dismiss(),
			act: async () => {
				await dismissChangeRequest(tool, request);
				opened = false;
			},
		};
	});
</script>

<Sheet
	{opened}
	class="change-request-sheet"
	backdrop
	closeByBackdropClick
	swipeToClose
	onSheetClosed={onclose}
	data-testid="change-request-sheet"
>
	<div class="swipe-handler"></div>
	<Block>
		<div class="tool">
			{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
			<div class="name-and-date">
				<h2>{tool.name}</h2>
				<p>{whenSent(request)}</p>
			</div>
			{#if isSent}
				<Chip
					text={myRequestStateTag(request)}
					class="request-state {request.state}"
					data-state={request.state}
				/>
			{/if}
		</div>
		{#if request.title}<h3>{request.title}</h3>{/if}
		<p class="summary" data-testid="change-request-sheet-summary">
			{request.summary || m.change_request_no_summary()}
		</p>
		{#if facts.length > 0}
			<div class="facts">
				{#each facts as fact (fact)}<Chip text={fact} outline />{/each}
			</div>
		{/if}
		{#if action}
			<Button
				fill
				large
				round
				color={action.color}
				onClick={action.act}
				data-testid="change-request-sheet-action"
			>
				{action.label}
			</Button>
		{/if}
	</Block>
</Sheet>

<style>
	:global(.change-request-sheet) {
		--f7-sheet-height: auto;
		height: auto;
		max-height: 85vh;
		border-radius: 16px 16px 0 0;
	}

	:global(.change-request-sheet .sheet-modal-inner) {
		overflow-y: auto;
	}

	:global(.change-request-sheet .block) {
		margin: 0;
		padding-block: 20px calc(16px + var(--f7-safe-area-bottom));
	}

	.tool {
		display: flex;
		align-items: flex-start;
		gap: 12px;
	}

	.tool img {
		width: 48px;
		height: 48px;
		border-radius: 12px;
	}

	.tool h2 {
		margin: 0;
		font-size: 20px;
	}

	.tool p {
		margin: 2px 0 0;
		color: var(--f7-block-footer-text-color);
	}

	.name-and-date {
		flex: 1;
		min-width: 0;
	}

	h3 {
		margin: 16px 0 0;
		font-size: 17px;
	}

	.summary {
		margin: 8px 0 0;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.facts {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		margin-block-start: 12px;
	}

	.facts :global(.chip) {
		margin: 0;
	}

	:global(.change-request-sheet .button) {
		margin-block-start: 20px;
	}
</style>
