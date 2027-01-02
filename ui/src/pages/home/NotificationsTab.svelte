<script lang="ts">
	import { mdiBellOutline, mdiNotificationClearAll } from '@mdi/js';
	import {
		BlockFooter,
		BlockTitle,
		Button,
		Chip,
		List,
		ListItem,
		SwipeoutActions,
		SwipeoutButton,
	} from 'framework7-svelte';

	import AuthorAvatar from '../../lib/AuthorAvatar.svelte';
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
		authorRequests,
		myRequests,
		requestsToAnswer,
	} from '../../lib/requests-of-all-tools.svelte';
	import { showAuthors } from '../../lib/tool-actions';

	let { isShown }: { isShown: boolean } = $props();

	const wantToBeAuthors = authorRequests();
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

	function dismiss(tool: Tool, request: MyChangeRequest) {
		dismissChangeRequest(tool, request).catch(error =>
			alertFailure(m.change_request_dismiss_failed(), error),
		);
	}
	const waiting = $derived(
		sent.all.filter(({ request }) => !isAnswered(request)),
	);
	const answered = $derived(
		sent.all.filter(({ request }) => isAnswered(request)),
	);

	function clearAnswers() {
		for (const { tool, request } of answered) dismiss(tool, request);
	}

	const isEmpty = $derived(
		!wantToBeAuthors.isPending &&
			!received.isPending &&
			!sent.isPending &&
			wantToBeAuthors.all.length === 0 &&
			received.all.length === 0 &&
			sent.all.length === 0,
	);
</script>

{#if isEmpty}
	<div class="empty" data-testid="notifications-empty">
		<div class="empty-icon">
			<MdiIcon path={mdiBellOutline} size={64} />
		</div>
		<BlockTitle large>{m.notifications_empty()}</BlockTitle>
		<BlockFooter>{m.notifications_empty_hint()}</BlockFooter>
	</div>
{:else}
	{#if wantToBeAuthors.all.length > 0}
		<BlockTitle>{m.author_requests()}</BlockTitle>
		<List insetIos strongIos dividersIos>
			{#each wantToBeAuthors.all as { tool, request } (request.hash)}
				<!-- Answered among the tool's authors, where who they join shows. -->
				<ListItem
					link="#"
					title={request.name}
					footer={m.author_request_for_tool({ tool: tool.name })}
					data-testid="notifications-author-request"
					onClick={() => showAuthors(tool.id)}
				>
					{#snippet media()}<AuthorAvatar avatar={request.avatar} />{/snippet}
				</ListItem>
			{/each}
		</List>
	{/if}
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
	{#if waiting.length > 0}
		<BlockTitle>{m.change_requests_sent()}</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each waiting as { tool, request } (request.hash)}
				<ListItem
					link="#"
					data-testid="requests-sent"
					data-state={request.state}
					onClick={() => (shown = { tool, hash: request.hash, isMine: true })}
				>
					{#snippet media()}
						{#if tool.iconUrl}<img
								class="icon"
								src={tool.iconUrl}
								alt=""
							/>{/if}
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
				</ListItem>
			{/each}
		</List>
	{/if}
	{#if answered.length > 0}
		<BlockTitle class="with-action">
			<span>{m.change_requests_answered()}</span>
			<Button
				small
				round
				class="clear"
				onClick={clearAnswers}
				data-testid="requests-answered-clear"
			>
				<MdiIcon path={mdiNotificationClearAll} size={16} />
				<span>{m.change_requests_clear()}</span>
			</Button>
		</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each answered as { tool, request } (request.hash)}
				<!-- Put away as a notification is: swiped aside. -->
				<ListItem
					swipeout
					link="#"
					data-testid="requests-answered"
					data-state={request.state}
					onClick={() => (shown = { tool, hash: request.hash, isMine: true })}
					onSwipeoutDeleted={() => dismiss(tool, request)}
				>
					{#snippet media()}
						{#if tool.iconUrl}<img
								class="icon"
								src={tool.iconUrl}
								alt=""
							/>{/if}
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
					<SwipeoutActions right>
						<SwipeoutButton delete overswipe color="red">
							{m.change_request_dismiss()}
						</SwipeoutButton>
					</SwipeoutActions>
				</ListItem>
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

	/* The section's title, and what clears it, on one line. */
	:global(.block-title.with-action) {
		display: flex;
		align-items: center;
		justify-content: space-between;
		overflow: visible;
	}

	/* As wide as its word: a block title stretches what is in it. */
	:global(.with-action .button.clear) {
		flex: none;
		width: auto;
		gap: 6px;
		padding-inline: 12px 14px;
		/* Neutral: it is not the page's main action. */
		color: var(--f7-text-color);
	}

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
