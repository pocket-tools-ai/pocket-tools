<script lang="ts">
	import { mdiCheck, mdiClose } from '@mdi/js';
	import { ListItem } from 'framework7-svelte';

	import AuthorAvatar from './AuthorAvatar.svelte';
	import MdiIcon from './MdiIcon.svelte';
	import { acceptAuthor, declineAuthor } from './authors';
	import type { AuthorRequestInfo } from './bindings';
	import { m } from './paraglide/messages.js';
	import type { Tool } from './queries/tools';

	let {
		tool,
		request,
		namesTool = false,
	}: { tool: Tool; request: AuthorRequestInfo; namesTool?: boolean } = $props();

	let isAnswering = $state(false);

	async function answer(
		give: (tool: Tool, request: AuthorRequestInfo) => Promise<unknown>,
	) {
		isAnswering = true;
		await give(tool, request).finally(() => (isAnswering = false));
	}
</script>

<ListItem
	title={request.name}
	footer={namesTool
		? m.author_request_for_tool({ tool: tool.name })
		: undefined}
	data-testid="author-request"
>
	{#snippet media()}<AuthorAvatar avatar={request.avatar} />{/snippet}
	{#snippet after()}
		<span class="answers">
			<button
				type="button"
				aria-label={m.author_request_decline_name({ name: request.name })}
				disabled={isAnswering}
				data-testid="author-request-decline"
				onclick={() => answer(declineAuthor)}
			>
				<MdiIcon path={mdiClose} size={22} />
			</button>
			<button
				type="button"
				class="accept"
				aria-label={m.author_request_accept_name({ name: request.name })}
				disabled={isAnswering}
				data-testid="author-request-accept"
				onclick={() => answer(acceptAuthor)}
			>
				<MdiIcon path={mdiCheck} size={22} />
			</button>
		</span>
	{/snippet}
</ListItem>

<style>
	.answers {
		display: flex;
		gap: 12px;
	}

	button {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		padding: 0;
		border: none;
		border-radius: 50%;
		color: var(--f7-list-item-title-text-color, inherit);
		background: rgba(127, 127, 127, 0.16);
	}

	button.accept {
		color: var(--f7-md-on-primary, #fff);
		background: var(--f7-theme-color);
	}

	button:disabled {
		opacity: 0.4;
	}
</style>
