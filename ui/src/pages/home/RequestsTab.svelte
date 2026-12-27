<script lang="ts">
	import { mdiInboxArrowDownOutline } from '@mdi/js';
	import {
		BlockFooter,
		BlockTitle,
		Chip,
		List,
		ListItem,
	} from 'framework7-svelte';

	import ChangeRequestSheet from '../../lib/ChangeRequestSheet.svelte';
	import MdiIcon from '../../lib/MdiIcon.svelte';
	import type { ChangeRequestInfo } from '../../lib/bindings';
	import {
		myRequestStateTag,
		titleOrChangedFiles,
		whenSent,
	} from '../../lib/change-requests';
	import { m } from '../../lib/paraglide/messages.js';
	import type { Tool } from '../../lib/queries/tools';
	import {
		myRequests,
		requestsToAnswer,
	} from '../../lib/requests-of-all-tools.svelte';

	const received = requestsToAnswer();
	const sent = myRequests();
	let shown = $state<{
		tool: Tool;
		request: ChangeRequestInfo;
		isSent: boolean;
	}>();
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
					onClick={() => (shown = { tool, request, isSent: false })}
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
				<ListItem
					link="#"
					data-testid="requests-sent"
					data-state={request.state}
					onClick={() => (shown = { tool, request, isSent: true })}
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
{/if}
{#if shown}
	{#key shown.request.hash}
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

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
