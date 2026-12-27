<script lang="ts">
	import { mdiClose, mdiInboxArrowDownOutline } from '@mdi/js';
	import {
		BlockFooter,
		BlockTitle,
		Chip,
		List,
		ListItem,
		SwipeoutActions,
		SwipeoutButton,
		f7,
	} from 'framework7-svelte';

	import ChangeRequestSheet from '../../lib/ChangeRequestSheet.svelte';
	import MdiIcon from '../../lib/MdiIcon.svelte';
	import type { MyChangeRequest } from '../../lib/bindings';
	import {
		isAnswered,
		unseenAnswersByTool,
	} from '../../lib/change-request-answers';
	import { changeRequestToShow } from '../../lib/change-request-to-show.svelte';
	import {
		dismissChangeRequest,
		markAnswersSeen,
		myRequestStateTag,
		titleOrChangedFiles,
		whenSent,
	} from '../../lib/change-requests';
	import { alertFailure } from '../../lib/dialogs';
	import { m } from '../../lib/paraglide/messages.js';
	import type { Tool } from '../../lib/queries/tools';
	import {
		myRequests,
		requestsToAnswer,
	} from '../../lib/requests-of-all-tools.svelte';

	let { isShown }: { isShown: boolean } = $props();

	const received = requestsToAnswer();
	const sent = myRequests();
	let shown = $state<{ tool: Tool; hash: string; isMine: boolean }>();

	// Those that come in while the tab shows are seen as well.
	const markedSeen = new Set<string>();
	$effect(() => {
		if (!isShown) return;
		const unseen = unseenAnswersByTool(
			sent.all.filter(({ request }) => !markedSeen.has(request.hash)),
		);
		for (const hashes of unseen.values())
			hashes.forEach(hash => markedSeen.add(hash));
		if (unseen.size === 0) return;
		markAnswersSeen(unseen).catch(error =>
			console.error('Could not mark the answers as seen', error),
		);
	});

	$effect(() => {
		const wanted = changeRequestToShow.current;
		if (!wanted || received.isPending || sent.isPending) return;
		const isWanted = (tool: Tool, hash: string) =>
			tool.id === wanted.toolId && hash === wanted.hash;
		const toAnswer = received.all.find(({ tool, request }) =>
			isWanted(tool, request.hash),
		);
		const mine = sent.all.find(({ tool, request }) =>
			isWanted(tool, request.hash),
		);
		const found = toAnswer ?? mine;
		if (found)
			shown = { tool: found.tool, hash: wanted.hash, isMine: !toAnswer };
		changeRequestToShow.done();
	});

	/** As a full swipe does, with the row going the same way. */
	function removeRow(event: MouseEvent) {
		event.stopPropagation();
		const row = (event.currentTarget as HTMLElement).closest('li.swipeout');
		if (row) f7.swipeout.delete(row as HTMLElement);
	}

	function dismiss(tool: Tool, request: MyChangeRequest) {
		dismissChangeRequest(tool, request).catch(error =>
			alertFailure(m.change_request_dismiss_failed(), error),
		);
	}
	const isEmpty = $derived(
		!received.isPending &&
			!sent.isPending &&
			received.all.length === 0 &&
			sent.all.length === 0,
	);
</script>

{#if isEmpty}
	<div class="empty" data-testid="requests-empty">
		<div class="empty-icon">
			<MdiIcon path={mdiInboxArrowDownOutline} size={64} />
		</div>
		<BlockTitle large>{m.change_requests_empty()}</BlockTitle>
		<BlockFooter>{m.change_requests_empty_hint()}</BlockFooter>
	</div>
{:else}
	{#if received.all.length > 0}
		<BlockTitle>{m.change_requests_received()}</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each received.all as { tool, request } (request.hash)}
				<ListItem
					link="#"
					title={tool.name}
					after={whenSent(request)}
					text={titleOrChangedFiles(request)}
					data-testid="requests-request"
					data-behind-main={request.isBehindMain}
					onClick={() => (shown = { tool, hash: request.hash, isMine: false })}
				>
					{#snippet media()}
						{#if tool.iconUrl}<img
								class="icon"
								src={tool.iconUrl}
								alt=""
							/>{/if}
					{/snippet}
				</ListItem>
			{/each}
		</List>
	{/if}
	{#if sent.all.length > 0}
		<BlockTitle>{m.change_requests_sent()}</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each sent.all as { tool, request } (request.hash)}
				{@const showSheet = () =>
					(shown = { tool, hash: request.hash, isMine: true })}
				{#snippet media()}
					{#if tool.iconUrl}<img class="icon" src={tool.iconUrl} alt="" />{/if}
				{/snippet}
				{#snippet title()}{tool.name}{/snippet}
				{#snippet after()}
					<Chip
						text={myRequestStateTag(request)}
						class="request-state {request.state}"
						data-testid="requests-sent-state"
					/>
				{/snippet}
				{#snippet text()}
					<span class="title-and-date">
						<span class="request-title">{titleOrChangedFiles(request)}</span>
						<span class="date">{whenSent(request)}</span>
					</span>
				{/snippet}
				{#if isAnswered(request)}
					<!-- Put away as a notification is: swiped aside, or closed. -->
					<ListItem
						swipeout
						class="answered"
						data-testid="requests-sent"
						data-state={request.state}
						onClick={showSheet}
						onSwipeoutDeleted={() => dismiss(tool, request)}
						{media}
						{title}
						{after}
						{text}
					>
						{#snippet contentEnd()}
							<button
								type="button"
								class="dismiss"
								aria-label={m.change_request_dismiss()}
								title={m.change_request_dismiss()}
								onclick={removeRow}
								data-testid="requests-sent-dismiss"
							>
								<MdiIcon path={mdiClose} size={20} />
							</button>
						{/snippet}
						<SwipeoutActions right>
							<SwipeoutButton delete overswipe color="red">
								{m.change_request_dismiss()}
							</SwipeoutButton>
						</SwipeoutActions>
					</ListItem>
				{:else}
					<ListItem
						link="#"
						data-testid="requests-sent"
						data-state={request.state}
						onClick={showSheet}
						{media}
						{title}
						{after}
						{text}
					/>
				{/if}
			{/each}
		</List>
	{/if}
{/if}
{#if shown}
	{#key shown.hash}
		<ChangeRequestSheet {...shown} onclose={() => (shown = undefined)} />
	{/key}
{/if}

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		margin-block-start: 18vh;
	}

	.empty-icon {
		display: grid;
		place-items: center;
		width: 136px;
		height: 136px;
		border-radius: 50%;
		background: rgb(from var(--f7-theme-color) r g b / 12%);
		color: var(--f7-text-color);
	}

	/* Material colours a block's title as the theme: here it is what the
	   screen says, in the page's own text colour. */
	.empty :global(.block-title) {
		color: var(--f7-text-color);
	}

	.empty :global(.block-footer) {
		max-width: 32ch;
	}

	/* The date under the state, as the received list has it on the right. */
	.title-and-date {
		display: flex;
		gap: 12px;
	}

	.request-title {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.date {
		flex: none;
	}

	/* Small beside a name, tinted in the colour of what it says. */
	:global(.chip.request-state) {
		--f7-chip-height: 20px;
		--f7-chip-font-size: 11px;
		--f7-chip-padding-horizontal: 8px;
		--f7-chip-font-weight: 500;
	}

	:global(.chip.request-state.waiting) {
		--f7-chip-bg-color: rgb(from var(--f7-theme-color) r g b / 18%);
		--f7-chip-text-color: var(--f7-theme-color);
	}

	:global(.chip.request-state.accepted) {
		--f7-chip-bg-color: rgb(from var(--f7-color-green) r g b / 18%);
		--f7-chip-text-color: var(--f7-color-green);
	}

	:global(.chip.request-state.declined) {
		--f7-chip-bg-color: rgb(from var(--f7-text-color) r g b / 10%);
		--f7-chip-text-color: var(--f7-text-color);
		opacity: 0.7;
	}

	/* Where a link's chevron would be. */
	.dismiss {
		display: grid;
		place-items: center;
		flex: none;
		align-self: center;
		width: 40px;
		height: 40px;
		margin-inline: 4px;
		padding: 0;
		border: none;
		border-radius: 50%;
		background: none;
		color: var(--f7-list-chevron-icon-color, var(--f7-text-color));
		cursor: pointer;
	}

	.dismiss:active {
		background: rgb(from var(--f7-text-color) r g b / 10%);
	}

	:global(li.answered .item-content) {
		cursor: pointer;
	}

	/* The button takes the space a link's inner padding keeps for its chevron. */
	:global(li.answered .item-inner) {
		padding-inline-end: 0;
	}

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
