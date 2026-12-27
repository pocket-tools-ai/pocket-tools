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
					title={tool.name}
					text={titleOrChangedFiles(request)}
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
					{#snippet after()}
						<Chip
							outline
							text={myRequestStateTag(request)}
							class="state-tag"
							data-testid="requests-sent-tag"
						/>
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

	/* Beside a list item, smaller than a chip on its own. */
	:global(.chip.state-tag) {
		--f7-chip-height: 24px;
		--f7-chip-font-size: 12px;
	}

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
