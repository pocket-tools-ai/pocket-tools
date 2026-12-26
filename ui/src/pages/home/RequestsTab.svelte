<script lang="ts">
	import { mdiInboxArrowDownOutline } from '@mdi/js';
	import { BlockFooter, BlockTitle, List, ListItem } from 'framework7-svelte';

	import MdiIcon from '../../lib/MdiIcon.svelte';
	import {
		tryOutChangeRequest,
		whatItChanges,
		whenSent,
	} from '../../lib/change-requests';
	import { m } from '../../lib/paraglide/messages.js';
	import { requestsToAnswer } from '../../lib/requests-to-answer.svelte';

	const requests = requestsToAnswer();
</script>

{#if !requests.isPending && requests.all.length === 0}
	<div class="empty" data-testid="requests-empty">
		<div class="empty-icon">
			<MdiIcon path={mdiInboxArrowDownOutline} size={64} />
		</div>
		<BlockTitle large>{m.change_requests_empty()}</BlockTitle>
		<BlockFooter>{m.change_requests_empty_hint()}</BlockFooter>
	</div>
{:else}
	<List mediaList insetIos strongIos dividersIos>
		{#each requests.all as { tool, request } (request.hash)}
			<ListItem
				link="#"
				title={tool.name}
				after={whenSent(request)}
				text={whatItChanges(request)}
				data-testid="requests-request"
				data-behind-main={request.isBehindMain}
				onClick={() => tryOutChangeRequest(tool.id, request)}
			>
				{#snippet media()}
					{#if tool.iconUrl}<img class="icon" src={tool.iconUrl} alt="" />{/if}
				{/snippet}
			</ListItem>
		{/each}
	</List>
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
