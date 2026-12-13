<script lang="ts">
	import { mdiInboxArrowDownOutline } from '@mdi/js';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import { type ChangeRequest, backend } from '../lib/backend';
	import { withPreloader } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import { showEditor } from '../lib/show-editor';
	import { useSignal } from '../lib/use-signal';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);
	const tools = useSignal(() => backend.tools.value);
	const changeRequests = useSignal(() => backend.changeRequests.value);
	const tool = $derived($tools.find(tool => tool.id === toolId));
	const waiting = $derived($changeRequests[toolId]?.waiting ?? []);

	/** Opens the request in the tool editor, on the newest version. */
	async function tryOut(request: ChangeRequest) {
		const editorId = await withPreloader(
			m.change_request_opening(),
			m.change_request_open_failed(),
			() => backend.openChangeRequest(toolId, request.hash),
		);
		if (editorId) {
			const name = (await draftName(editorId)) ?? tool?.name ?? '';
			showEditor(editorId, name, { request: true });
		}
	}

	/** What the draft calls the tool: the request may rename it. */
	async function draftName(editorId: string): Promise<string | undefined> {
		try {
			const response = await fetch(backend.draftUrl(editorId, 'manifest.json'));
			const manifest: { name?: string } = await response.json();
			return manifest.name;
		} catch {
			return undefined;
		}
	}

	function sent(request: ChangeRequest) {
		// Operations are timed in microseconds.
		return new Date(request.timestamp / 1000).toLocaleString(undefined, {
			dateStyle: 'medium',
			timeStyle: 'short',
		});
	}

	function about(request: ChangeRequest) {
		const facts = [];
		if (request.changesRules) facts.push(m.change_request_changes_rules());
		if (request.outdated) facts.push(m.change_request_outdated());
		if (request.touches) facts.push(request.touches.join(', '));
		return facts.join(' · ');
	}
</script>

<Page name="change-requests" data-testid="change-requests-page">
	<Navbar
		title={m.tool_change_requests_title()}
		subtitle={tool?.name}
		backLink
	/>

	{#if waiting.length === 0}
		<div class="empty" data-testid="change-requests-empty">
			<MdiIcon path={mdiInboxArrowDownOutline} size={56} />
			<BlockTitle>{m.change_requests_empty()}</BlockTitle>
		</div>
	{:else}
		<List mediaList inset strong>
			{#each waiting as request (request.hash)}
				<ListItem
					link="#"
					title={m.change_request_title()}
					after={sent(request)}
					text={about(request)}
					data-testid="change-request"
					data-outdated={request.outdated}
					onClick={() => tryOut(request)}
				/>
			{/each}
		</List>
		<BlockFooter>{m.change_requests_hint()}</BlockFooter>
	{/if}
</Page>

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		margin-block-start: 18vh;
		color: var(--f7-list-item-footer-text-color);
	}
</style>
