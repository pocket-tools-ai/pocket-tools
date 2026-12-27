<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { Block, Button, Chip, Popup, Sheet } from 'framework7-svelte';
	import { onMount } from 'svelte';

	import type { ChangeRequestInfo } from './bindings';
	import { unseenAnswersByTool } from './change-request-answers';
	import {
		markAnswersSeen,
		myRequestStateTag,
		requestFlags,
		tryOutChangeRequest,
		whenSent,
		withdrawChangeRequest,
	} from './change-requests';
	import { m } from './paraglide/messages.js';
	import { type Tool, toolQueries } from './queries/tools';

	let {
		tool,
		hash,
		isMine,
		onclose,
	}: {
		tool: Tool;
		hash: string;
		isMine: boolean;
		onclose(): void;
	} = $props();

	// Where Home's tabs go down the side: a computer's window, where a sheet
	// would span all of it.
	const isWide = matchMedia('(min-width: 960px)').matches;
	let opened = $state(false);
	let isBusy = $state(false);

	// Not open from the start, or it would not slide in.
	onMount(() => {
		opened = true;
	});

	const mine = createQuery(() => ({
		...toolQueries.myChangeRequests(tool.id),
		enabled: isMine,
	}));
	const toAnswer = createQuery(() => ({
		...toolQueries.changeRequestsToAnswer(tool.id),
		enabled: !isMine,
	}));
	const requests = $derived(isMine ? mine.data : toAnswer.data);
	const live = $derived(requests?.find(request => request.hash === hash));
	const isGone = $derived(requests !== undefined && !live);
	// Still shown as the sheet slides out, once it is gone.
	let lastSeen: ChangeRequestInfo | undefined;
	const request = $derived.by(() => {
		if (live) lastSeen = live;
		return live ?? lastSeen;
	});

	$effect(() => {
		if (isGone) opened = false;
	});

	const flags = $derived(request ? requestFlags(request) : []);

	async function whileBusy(act: () => Promise<unknown>) {
		if (isBusy) return;
		isBusy = true;
		try {
			await act();
		} finally {
			isBusy = false;
		}
	}

	const action = $derived.by(() => {
		if (!live) return undefined;
		const shown = live;
		const isWaiting = live.state === 'waiting';
		if (!isMine && !isWaiting) return undefined;
		if (!isMine)
			return {
				label: m.change_request_review(),
				isDestructive: false,
				act: () =>
					whileBusy(async () => {
						opened = false;
						await tryOutChangeRequest(tool.id, shown);
					}),
			};
		if (!isWaiting) return undefined;
		return {
			label: m.change_request_withdraw(),
			isDestructive: true,
			act: () =>
				whileBusy(async () => {
					if (await withdrawChangeRequest(tool, shown)) opened = false;
				}),
		};
	});

	let isMarkedSeen = false;
	$effect(() => {
		if (!isMine || isMarkedSeen || !mine.data) return;
		const unseen = unseenAnswersByTool(
			mine.data
				.filter(request => request.hash === hash)
				.map(request => ({ tool, request })),
		);
		if (unseen.size === 0) return;
		isMarkedSeen = true;
		markAnswersSeen(unseen).catch(error =>
			console.error('Could not mark the answer as seen', error),
		);
	});
</script>

{#if isWide}
	<Popup
		{opened}
		class="change-request-sheet change-request-dialog"
		backdrop
		closeByBackdropClick
		onPopupClosed={onclose}
		data-testid="change-request-sheet"
	>
		{@render content()}
	</Popup>
{:else}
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
		{@render content()}
	</Sheet>
{/if}

{#snippet content()}
	{#if request}
		<Block>
			<div class="tool">
				{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				<div class="name-and-date">
					<h2>{tool.name}</h2>
					<p>{whenSent(request)}</p>
				</div>
				{#if isMine}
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
			{#if flags.length > 0}
				<div class="facts">
					{#each flags as flag (flag)}<Chip text={flag} outline />{/each}
				</div>
			{/if}
			{#if action}
				<Button
					fill={!action.isDestructive}
					outline={action.isDestructive}
					large
					round
					color={action.isDestructive ? 'red' : undefined}
					disabled={isBusy}
					onClick={action.act}
					data-testid="change-request-sheet-action"
				>
					{action.label}
				</Button>
			{/if}
		</Block>
	{/if}
{/snippet}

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

	/* Centred as a dialog, as tall as what it says, also in a window too
	   short for Framework7's own centred popup. */
	:global(.popup.change-request-sheet.change-request-dialog) {
		inset: 0;
		margin: auto;
		width: min(520px, calc(100% - 32px));
		height: fit-content;
		max-height: 85vh;
		overflow-y: auto;
		border-radius: var(--f7-popup-tablet-border-radius);
	}

	:global(.change-request-dialog .block) {
		padding: 24px;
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
