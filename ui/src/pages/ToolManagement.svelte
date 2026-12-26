<script lang="ts">
	import {
		mdiSourceFork,
		mdiContentSaveOutline,
		mdiDeleteOutline,
		mdiPencilOutline,
		mdiSendClockOutline,
		mdiShareVariantOutline,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		Toggle,
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import {
		type ChangeRequestInfo,
		type BridgedCallPermissions,
		commands,
	} from '../lib/bindings';
	import { withPreloader } from '../lib/dialogs';
	import { saveMicrophonePermission } from '../lib/microphone';
	import { bridgedCallTitle } from '../lib/bridged-call-title';
	import { m } from '../lib/paraglide/messages.js';
	import { showEditor } from '../lib/show-editor';
	import {
		cloneTool,
		deleteTool,
		editTool,
		exportTool,
		shareTool,
	} from '../lib/tool-actions';
	import { toolQueries } from '../lib/queries/tools';
	import { shownPath } from '../lib/tool-files';

	let {
		f7route,
		f7router,
	}: {
		f7route: { params: { toolId: string } };
		f7router: { back(): void };
	} = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const requestsToAnswer = createQuery(() =>
		toolQueries.changeRequestsToAnswer(toolId),
	);
	const myNewestRequest = createQuery(() =>
		toolQueries.myNewestChangeRequest(toolId),
	);
	const installed = createQuery(() => toolQueries.installed());
	const callPermissions = createQuery(() =>
		toolQueries.bridgedCallPermissions(toolId),
	);
	const tool = $derived(toolQuery.data);
	const toAnswer = $derived(requestsToAnswer.data);
	const myRequest = $derived(myNewestRequest.data);

	// Exporting writes a file, which only a desktop has where to put.
	const actions = $derived(
		tool
			? [
					{
						id: 'edit',
						icon: mdiPencilOutline,
						label: m.tool_edit(),
						act: () => editTool(tool),
					},
					{
						id: 'share',
						icon: mdiShareVariantOutline,
						label: m.tool_share(),
						act: () => shareTool(tool),
					},
					{
						id: 'clone',
						icon: mdiSourceFork,
						label: m.tool_clone(),
						act: () => cloneTool(tool),
					},
					...(f7.device.desktop
						? [
								{
									id: 'export',
									icon: mdiContentSaveOutline,
									label: m.tool_save_file(),
									act: () => exportTool(tool),
								},
							]
						: []),
				]
			: [],
	);

	function namesOfGranted(permissions: BridgedCallPermissions) {
		const names = permissions.targets
			.filter(({ permission }) => permission === 'granted')
			.map(({ toolId }) => installed.data?.find(({ id }) => id === toolId))
			.map(tool => tool?.name);
		return names.join(', ') || m.bridged_calls_nobody();
	}

	/** The switch is drawn again when what it was moved to was not saved. */
	let timesNotSaved = $state(0);
	let savingMicrophone = $state(false);

	async function letItUseMicrophone(isLet: boolean) {
		if (isLet === (tool?.microphonePermission === 'granted')) return;
		const permission = isLet ? 'granted' : 'denied';
		savingMicrophone = true;
		const isSaved = await saveMicrophonePermission(toolId, permission);
		savingMicrophone = false;
		if (!isSaved) timesNotSaved += 1;
	}

	/** Opens the request in the tool editor, on the newest version. */
	async function openChangeRequest(request: ChangeRequestInfo) {
		const opened = await withPreloader(
			m.change_request_opening(),
			m.change_request_open_failed(),
			() => commands.openChangeRequest(toolId, request.hash),
		);
		if (opened) showEditor(opened);
	}

	function sentDate(request: ChangeRequestInfo) {
		// Operations are withDurationLogged in microseconds.
		return new Date(request.timestamp / 1000).toLocaleString(undefined, {
			dateStyle: 'medium',
			timeStyle: 'short',
		});
	}

	function changeRequestFacts(request: ChangeRequestInfo) {
		const facts = [];
		if (request.changesRules) facts.push(m.change_request_changes_rules());
		if (request.isBehindMain) facts.push(m.change_request_behind_main());
		if (request.changedFiles)
			facts.push(request.changedFiles.map(shownPath).join(', '));
		return facts.join(' · ');
	}
</script>

<Page name="tool-manage" data-testid="tool-manage-page">
	<Navbar title={m.tool_manage()} backLink transparent={!theme.ios} />

	{#if tool}
		<div class="header">
			{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
			<div>
				<h1>{tool.name}</h1>
				<p>
					{tool.isAuthor ? m.tool_info_yours() : m.tool_info_shared()}
				</p>
			</div>
		</div>

		<!-- What can be done with it, as round buttons with their
		     names under them. -->
		<div class="actions">
			{#each actions as action (action.id)}
				<button
					type="button"
					class="action"
					onclick={action.act}
					data-testid="tool-manage-{action.id}"
				>
					<span class="circle"><MdiIcon path={action.icon} /></span>
					<span>{action.label}</span>
				</button>
			{/each}
		</div>

		{#if tool.isAuthor && toAnswer}
			<BlockTitle>{m.tool_change_requests_title()}</BlockTitle>
			{#if toAnswer.length === 0}
				<List insetIos strongIos dividersIos>
					<ListItem
						footer={m.change_requests_empty()}
						data-testid="change-requests-empty"
					/>
				</List>
			{:else}
				<List mediaList insetIos strongIos dividersIos>
					{#each toAnswer as request (request.hash)}
						<ListItem
							link="#"
							title={m.change_request_title()}
							after={sentDate(request)}
							text={changeRequestFacts(request)}
							data-testid="change-request"
							data-behind-main={request.isBehindMain}
							onClick={() => openChangeRequest(request)}
						/>
					{/each}
				</List>
				<BlockFooter>{m.change_requests_hint()}</BlockFooter>
			{/if}
		{/if}

		{#if myRequest}
			<List insetIos strongIos dividersIos>
				<ListItem
					title={{
						waiting: m.tool_my_request_waiting(),
						accepted: m.tool_my_request_accepted(),
						declined: m.tool_my_request_declined(),
					}[myRequest.state]}
					data-testid="tool-manage-my-request"
					data-state={myRequest.state}
				>
					{#snippet media()}
						<MdiIcon path={mdiSendClockOutline} size={22} />
					{/snippet}
				</ListItem>
			</List>
		{/if}

		{#if callPermissions.data?.length}
			<BlockTitle>{m.bridged_calls_title()}</BlockTitle>
			<List mediaList insetIos strongIos dividersIos>
				{#each callPermissions.data as permissions (permissions.functionHash)}
					<ListItem
						link={`/tool/${toolId}/calls/${permissions.functionHash}/`}
						title={bridgedCallTitle(permissions, installed.data)}
						text={namesOfGranted(permissions)}
						data-testid="tool-manage-bridged-call"
					/>
				{/each}
			</List>
			<BlockFooter>{m.bridged_calls_hint()}</BlockFooter>
		{/if}

		{#if tool.microphonePermission}
			<BlockTitle>{m.microphone_title()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				<ListItem
					title={m.microphone_may_use()}
					data-testid="tool-manage-microphone"
				>
					{#snippet after()}
						{#key timesNotSaved}
							<Toggle
								checked={tool.microphonePermission === 'granted'}
								disabled={savingMicrophone}
								onToggleChange={letItUseMicrophone}
							/>
						{/key}
					{/snippet}
				</ListItem>
			</List>
		{/if}

		<!-- Handlers go in as onClick: an onclick would also land on the list
		     item, and run twice. -->
		<List insetIos strongIos dividersIos>
			<ListItem
				link="#"
				noChevron
				data-testid="tool-manage-delete"
				onClick={() => deleteTool(tool, () => f7router.back())}
			>
				{#snippet media()}
					<span class="text-color-red"
						><MdiIcon path={mdiDeleteOutline} size={22} /></span
					>
				{/snippet}
				{#snippet title()}
					<span class="text-color-red">{m.tool_delete()}</span>
				{/snippet}
			</ListItem>
		</List>
	{/if}
</Page>

<style>
	.header {
		display: flex;
		align-items: center;
		gap: 16px;
		padding: 16px var(--f7-block-padding-horizontal) 8px;
	}

	.header img {
		width: 72px;
		height: 72px;
		border-radius: 18px;
	}

	.header h1 {
		margin: 0;
		font-size: 24px;
	}

	.header p {
		margin: 4px 0 0;
		color: var(--f7-block-footer-text-color);
	}

	.actions {
		display: grid;
		grid-auto-flow: column;
		grid-auto-columns: 1fr;
		padding: 8px var(--f7-block-padding-horizontal) 4px;
	}

	.action {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		/* Framework7 stretches every button across its row. */
		width: auto;
		border: 0;
		padding: 0;
		background: none;
		color: var(--f7-theme-color);
		font: inherit;
		font-size: 13px;
		cursor: pointer;
	}

	.circle {
		display: grid;
		place-items: center;
		width: 56px;
		height: 56px;
		border-radius: 50%;
		background: rgb(from var(--f7-theme-color) r g b / 18%);
	}
</style>
