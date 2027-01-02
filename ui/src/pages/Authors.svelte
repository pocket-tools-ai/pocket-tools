<script lang="ts">
	import {
		mdiAccount,
		mdiAccountPlus,
		mdiClockOutline,
		mdiExitToApp,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PageLoading from '../lib/PageLoading.svelte';
	import {
		answerAuthorRequest,
		askToBeAuthor,
		authorCount,
		authorName,
		leaveAuthors,
		offerAuthorActions,
	} from '../lib/authors';
	import { messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import { identityQueries } from '../lib/queries/identity';
	import { toolQueries } from '../lib/queries/tools';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const authorsQuery = createQuery(() => toolQueries.authors(toolId));
	const requestsQuery = createQuery(() => toolQueries.authorRequests(toolId));
	const avatarQuery = createQuery(() => identityQueries.avatarUrl());
	const tool = $derived(toolQuery.data);
	const known = $derived(authorsQuery.data);
	const requests = $derived(requestsQuery.data ?? []);
	const myAvatarUrl = $derived(avatarQuery.data);
	const me = $derived(known?.authors.find(author => author.isMe));
	const others = $derived(known?.authors.filter(author => !author.isMe) ?? []);
	const authors = $derived(me ? [me, ...others] : others);
	// The last one stays: someone has to publish its versions.
	const isOneOfSeveral = $derived(!!me && authors.length > 1);
</script>

{#snippet person(avatarUrl?: string | null)}
	<span class="circle">
		{#if avatarUrl}
			<img src={avatarUrl} alt="" />
		{:else}
			<MdiIcon path={mdiAccount} size={26} />
		{/if}
	</span>
{/snippet}

<Page name="authors" data-testid="authors-page">
	<Navbar title={m.tool_authors()} backLink transparent={!theme.ios} />
	<div class="column">
		{#if tool}
			<div class="header">
				{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				<h1>{tool.name}</h1>
				{#if known}
					<p>
						{m.tool_authors_of_tool({ authors: authorCount(authors.length) })}
					</p>
				{/if}
			</div>
		{/if}
		<!-- Handlers go in as onClick: an onclick would also land on the list
		     item, and run twice. -->
		{#if requests.length > 0}
			<BlockTitle>{m.author_requests()}</BlockTitle>
			<List>
				{#each requests as request (request.hash)}
					<ListItem
						link="#"
						noChevron
						title={request.name}
						data-testid="authors-request"
						onClick={() => tool && answerAuthorRequest(tool, request)}
					>
						{#snippet media()}{@render person()}{/snippet}
					</ListItem>
				{/each}
			</List>
		{/if}
		{#if known}
			<BlockTitle>{authorCount(authors.length)}</BlockTitle>
			<List>
				{#if known.isWaitingToBeAuthor}
					<ListItem
						title={m.tool_author_waiting()}
						class="waiting"
						data-testid="authors-waiting"
					>
						{#snippet media()}
							<span class="circle">
								<MdiIcon path={mdiClockOutline} size={24} />
							</span>
						{/snippet}
					</ListItem>
				{:else if !me}
					<ListItem
						link="#"
						noChevron
						title={m.tool_author_ask()}
						data-testid="authors-ask"
						onClick={() => tool && askToBeAuthor(tool)}
					>
						{#snippet media()}
							<span class="circle action">
								<MdiIcon path={mdiAccountPlus} size={24} />
							</span>
						{/snippet}
					</ListItem>
				{/if}
				{#each authors as author (author.author)}
					{@const isRemovable = isOneOfSeveral && !author.isMe}
					<ListItem
						link={isRemovable ? '#' : undefined}
						noChevron
						title={authorName(author)}
						data-testid="authors-author"
						onClick={() =>
							isRemovable && tool && offerAuthorActions(tool, author)}
					>
						{#snippet media()}
							{@render person(author.isMe ? myAvatarUrl : null)}
						{/snippet}
						{#snippet after()}
							<span class="role">{m.tool_author_role()}</span>
						{/snippet}
					</ListItem>
				{/each}
			</List>

			{#if me && isOneOfSeveral}
				<List>
					<ListItem
						link="#"
						noChevron
						data-testid="authors-leave"
						onClick={() => tool && leaveAuthors(tool, me)}
					>
						{#snippet media()}
							<span class="circle plain text-color-red">
								<MdiIcon path={mdiExitToApp} size={24} />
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
		flex-direction: column;
		align-items: center;
		padding: 16px var(--f7-block-padding-horizontal) 8px;
		text-align: center;
	}

	.header img {
		width: 112px;
		height: 112px;
		border-radius: 28px;
	}

	.header h1 {
		margin: 16px 0 4px;
		font-size: 24px;
		font-weight: 500;
	}

	.header p {
		margin: 0;
		color: var(--f7-block-footer-text-color);
	}

	.circle {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		border-radius: 50%;
		overflow: hidden;
		color: var(--f7-theme-color);
		background: rgba(var(--f7-theme-color-rgb), 0.14);
	}

	.circle img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.circle.action {
		color: var(--f7-md-on-primary, #fff);
		background: var(--f7-theme-color);
	}

	.circle.plain {
		color: var(--f7-color-red);
		background: none;
	}

	.role {
		padding: 2px 8px;
		border-radius: 6px;
		font-size: 12px;
		color: var(--f7-theme-color);
		background: rgba(var(--f7-theme-color-rgb), 0.1);
	}

	.why {
		color: var(--f7-block-footer-text-color);
	}

	:global(.page[data-name='authors'] .waiting .item-title) {
		white-space: normal;
	}
</style>
