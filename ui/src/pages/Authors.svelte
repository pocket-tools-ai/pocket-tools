<script lang="ts">
	import {
		mdiAccountMinusOutline,
		mdiAccountOutline,
		mdiAccountPlusOutline,
		mdiClockOutline,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockFooter,
		Link,
		List,
		ListItem,
		Navbar,
		Page,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PageLoading from '../lib/PageLoading.svelte';
	import {
		askToBeAuthor,
		authorName,
		leaveAuthors,
		removeAuthor,
	} from '../lib/authors';
	import { messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import { toolQueries } from '../lib/queries/tools';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const authorsQuery = createQuery(() => toolQueries.authors(toolId));
	const tool = $derived(toolQuery.data);
	const known = $derived(authorsQuery.data);
	const authors = $derived(known?.authors ?? []);
	const me = $derived(authors.find(author => author.isMe));
	// The last one stays: someone has to publish its versions.
	const isOneOfSeveral = $derived(!!me && authors.length > 1);
</script>

<Page name="authors" data-testid="authors-page">
	<Navbar title={m.tool_authors()} backLink transparent={!theme.ios} />
	<div class="column">
		{#if tool}
			<div class="header">
				{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				<h1>{tool.name}</h1>
			</div>
		{/if}
		{#if known}
			<List insetIos strongIos dividersIos>
				{#each authors as author (author.author)}
					<ListItem title={authorName(author)} data-testid="authors-author">
						{#snippet media()}<MdiIcon path={mdiAccountOutline} />{/snippet}
						{#snippet after()}
							{#if isOneOfSeveral && !author.isMe}
								<Link
									iconOnly
									aria-label={m.tool_author_remove()}
									onclick={() => tool && removeAuthor(tool, author)}
									data-testid="authors-remove"
								>
									<MdiIcon path={mdiAccountMinusOutline} size={22} />
								</Link>
							{/if}
						{/snippet}
					</ListItem>
				{/each}
			</List>
			<BlockFooter>{m.tool_authors_hint()}</BlockFooter>

			<!-- Handlers go in as onClick: an onclick would also land on the list
			     item, and run twice. -->
			{#if known.isWaitingToBeAuthor}
				<List insetIos strongIos>
					<ListItem
						title={m.tool_author_waiting()}
						class="waiting"
						data-testid="authors-waiting"
					>
						{#snippet media()}<MdiIcon path={mdiClockOutline} />{/snippet}
					</ListItem>
				</List>
			{:else if !me}
				<List insetIos strongIos>
					<ListItem
						link="#"
						noChevron
						title={m.tool_author_ask()}
						data-testid="authors-ask"
						onClick={() => tool && askToBeAuthor(tool)}
					>
						{#snippet media()}<MdiIcon path={mdiAccountPlusOutline} />{/snippet}
					</ListItem>
				</List>
			{:else if isOneOfSeveral}
				<List insetIos strongIos>
					<ListItem
						link="#"
						noChevron
						data-testid="authors-leave"
						onClick={() => tool && leaveAuthors(tool, me)}
					>
						{#snippet media()}
							<span class="text-color-red">
								<MdiIcon path={mdiAccountMinusOutline} />
							</span>
						{/snippet}
						{#snippet title()}
							<span class="text-color-red">{m.tool_author_leave()}</span>
						{/snippet}
					</ListItem>
				</List>
			{/if}
		{:else if authorsQuery.isError}
			<Block class="text-align-center">
				<p>{m.tool_authors_read_failed()}</p>
				<p class="why">{messageOf(authorsQuery.error)}</p>
			</Block>
		{:else}
			<PageLoading />
		{/if}
	</div>
</Page>

<style>
	/* On a wide screen, what is read is kept to a column. */
	.column {
		max-width: 640px;
		margin-inline: auto;
	}

	.header {
		display: flex;
		align-items: center;
		gap: 16px;
		padding: 16px var(--f7-block-padding-horizontal) 8px;
	}

	.header img {
		width: 56px;
		height: 56px;
		border-radius: 14px;
	}

	.header h1 {
		margin: 0;
		font-size: 22px;
	}

	.why {
		color: var(--f7-block-footer-text-color);
	}

	:global(.page[data-name='authors'] .waiting .item-title) {
		white-space: normal;
	}
</style>
