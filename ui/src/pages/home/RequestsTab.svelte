<script lang="ts">
	import { mdiInboxArrowDownOutline } from '@mdi/js';
	import { BlockFooter, BlockTitle, List, ListItem } from 'framework7-svelte';

	import MdiIcon from '../../lib/MdiIcon.svelte';
	import {
		tryOutChangeRequest,
		whatItDoes,
		whenSent,
		withdrawChangeRequest,
	} from '../../lib/change-requests';
	import { m } from '../../lib/paraglide/messages.js';
	import {
		myRequests,
		requestsToAnswer,
	} from '../../lib/requests-of-all-tools.svelte';

	const incoming = requestsToAnswer();
	const outgoing = myRequests();
	const isEmpty = $derived(
		!incoming.isPending &&
			!outgoing.isPending &&
			incoming.all.length === 0 &&
			outgoing.all.length === 0,
	);
	const stateOf = {
		waiting: m.tool_my_request_waiting,
		accepted: m.tool_my_request_accepted,
		declined: m.tool_my_request_declined,
		withdrawn: m.change_request_withdrawn,
	};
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
	{#if incoming.all.length > 0}
		<BlockTitle>{m.change_requests_incoming()}</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each incoming.all as { tool, request } (request.hash)}
				<ListItem
					link="#"
					title={tool.name}
					after={whenSent(request)}
					text={whatItDoes(request)}
					data-testid="requests-request"
					data-behind-main={request.isBehindMain}
					onClick={() => tryOutChangeRequest(tool.id, request)}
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
	{#if outgoing.all.length > 0}
		<BlockTitle>{m.change_requests_outgoing()}</BlockTitle>
		<List mediaList insetIos strongIos dividersIos>
			{#each outgoing.all as { tool, request } (request.hash)}
				{@const isWaiting = request.state === 'waiting'}
				<ListItem
					link={isWaiting ? '#' : undefined}
					title={tool.name}
					subtitle={stateOf[request.state]()}
					after={whenSent(request)}
					text={whatItDoes(request)}
					data-testid="requests-mine"
					data-state={request.state}
					onClick={() => isWaiting && withdrawChangeRequest(tool, request)}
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

	.icon {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
</style>
