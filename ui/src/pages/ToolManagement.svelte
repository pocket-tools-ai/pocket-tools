<script lang="ts">
	import {
		mdiAccountEditOutline,
		mdiSourceFork,
		mdiContentSaveOutline,
		mdiDeleteOutline,
		mdiPencilOutline,
		mdiSendClockOutline,
		mdiShareVariantOutline,
		mdiUndoVariant,
		mdiUpdate,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PermissionSwitch from '../lib/PermissionSwitch.svelte';
	import { saveMicrophonePermission } from '../lib/microphone';
	import { sentence } from '../lib/sentence';
	import { saveHttpRequestDomainPermissions } from '../lib/http-request-dialogs';
	import { bridgedCallTitle, namesOfGranted } from '../lib/bridged-call-title';
	import ChangeRequestSheet from '../lib/ChangeRequestSheet.svelte';
	import {
		myRequestStateLabel,
		titleOrChangedFiles,
	} from '../lib/change-requests';
	import { m } from '../lib/paraglide/messages.js';
	import {
		cloneTool,
		deleteTool,
		editTool,
		exportTool,
		removeCustomization,
		shareTool,
	} from '../lib/tool-actions';
	import { toolQueries } from '../lib/queries/tools';
	import { showCustomizationMerge } from '../lib/show-tool';

	let {
		f7route,
		f7router,
	}: {
		f7route: { params: { toolId: string } };
		f7router: { currentRoute: { path: string }; back(): void };
	} = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const myRequests = createQuery(() => toolQueries.myChangeRequests(toolId));
	const installed = createQuery(() => toolQueries.installed());
	const callPermissions = createQuery(() =>
		toolQueries.bridgedCallPermissions(toolId),
	);
	const tool = $derived(toolQuery.data);
	const myRequest = $derived(myRequests.data?.[0]);
	let shownRequestHash = $state<string>();

	/** Unless something else, as a link, took the person away meanwhile. */
	function goBackToHome() {
		const isStillHere =
			f7router.currentRoute.path === `/tool/${toolId}/manage/`;
		if (isStillHere) f7router.back();
	}

	// Only a desktop has where to put the file.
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
						act: () => cloneTool(tool, goBackToHome),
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

		{#if myRequest}
			<List insetIos strongIos dividersIos>
				<ListItem
					link="#"
					title={myRequestStateLabel(myRequest)}
					footer={titleOrChangedFiles(myRequest)}
					onClick={() => (shownRequestHash = myRequest.hash)}
					data-testid="tool-manage-my-request"
					data-state={myRequest.state}
				>
					{#snippet media()}
						<MdiIcon path={mdiSendClockOutline} size={22} />
					{/snippet}
				</ListItem>
			</List>
		{/if}

		{#if tool.customization}
			<List insetIos strongIos dividersIos>
				{#if tool.customization === 'applied'}
					<ListItem
						title={m.tool_customized()}
						data-testid="tool-manage-customization"
						data-state={tool.customization}
					>
						{#snippet media()}
							<MdiIcon path={mdiAccountEditOutline} size={22} />
						{/snippet}
					</ListItem>
				{:else}
					<ListItem
						link="#"
						title={m.tool_customization_diverged()}
						data-testid="tool-manage-customization"
						data-state={tool.customization}
						onClick={() =>
							showCustomizationMerge(toolId, { replacing: 'managePage' })}
					>
						{#snippet media()}
							<MdiIcon path={mdiUpdate} size={22} />
						{/snippet}
					</ListItem>
				{/if}
				<ListItem
					link="#"
					noChevron
					title={m.tool_customization_remove()}
					data-testid="tool-manage-remove-customization"
					onClick={() => removeCustomization(tool)}
				>
					{#snippet media()}
						<MdiIcon path={mdiUndoVariant} size={22} />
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
						text={namesOfGranted(permissions, installed.data)}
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
						<PermissionSwitch
							isGranted={tool.microphonePermission === 'granted'}
							save={isLet =>
								saveMicrophonePermission(toolId, isLet ? 'granted' : 'denied')}
						/>
					{/snippet}
				</ListItem>
			</List>
		{/if}

		{#if tool.httpRequestDomains.length > 0}
			<BlockTitle>{m.http_requests_title()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				{#each tool.httpRequestDomains as { domain, purpose, permission } (domain)}
					<ListItem
						title={domain}
						data-testid="tool-manage-http-request-domain"
					>
						{#snippet after()}
							<PermissionSwitch
								isGranted={permission === 'granted'}
								save={isLet =>
									saveHttpRequestDomainPermissions(
										toolId,
										isLet ? { granted: [domain] } : { denied: [domain] },
									)}
							/>
						{/snippet}
					</ListItem>
				{/each}
			</List>
			<BlockFooter>{m.http_requests_hint()}</BlockFooter>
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

		{#if shownRequestHash}
			<ChangeRequestSheet
				{tool}
				hash={shownRequestHash}
				isMine
				onclose={() => (shownRequestHash = undefined)}
			/>
		{/if}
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
