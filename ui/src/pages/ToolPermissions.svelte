<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		theme,
	} from 'framework7-svelte';

	import PermissionSwitch from '../lib/PermissionSwitch.svelte';
	import { bridgedCallTitle, namesOfGranted } from '../lib/bridged-call-title';
	import { saveHttpRequestDomainPermission } from '../lib/http-request-dialogs';
	import { saveMicrophonePermission } from '../lib/microphone';
	import { saveOutsideLinksPermission } from '../lib/outside-links';
	import { m } from '../lib/paraglide/messages.js';
	import { toolQueries } from '../lib/queries/tools';

	let { f7route }: { f7route: { params: { toolId: string } } } = $props();

	const toolId = $derived(f7route.params.toolId);
	const toolQuery = createQuery(() => toolQueries.tool(toolId));
	const installed = createQuery(() => toolQueries.installed());
	const callPermissions = createQuery(() =>
		toolQueries.bridgedCallPermissions(toolId),
	);
	const tool = $derived(toolQuery.data);
	const asksNothing = $derived(
		callPermissions.data?.length === 0 &&
			!tool?.microphonePermission &&
			!tool?.outsideLinksPermission &&
			tool?.httpRequestDomains.length === 0,
	);
</script>

<Page name="tool-permissions" data-testid="tool-permissions-page">
	<Navbar title={m.tool_permissions()} backLink transparent={!theme.ios} />

	{#if tool}
		<div class="header">
			{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
			<div>
				<h1>{tool.name}</h1>
				<p>
					{tool.isAuthor ? m.tool_info_yours() : m.tool_info_invited()}
				</p>
			</div>
		</div>

		{#if asksNothing}
			<BlockFooter data-testid="tool-permissions-none">
				{m.tool_permissions_none()}
			</BlockFooter>
		{/if}

		{#if callPermissions.data?.length}
			<BlockTitle>{m.bridged_calls_from_others()}</BlockTitle>
			<List mediaList insetIos strongIos dividersIos>
				{#each callPermissions.data as permissions (permissions.functionHash)}
					<ListItem
						link={`/tool/${toolId}/calls/${permissions.functionHash}/`}
						title={bridgedCallTitle(permissions, installed.data)}
						text={namesOfGranted(permissions, installed.data)}
						data-testid="tool-permissions-bridged-call"
					/>
				{/each}
			</List>
		{/if}

		{#if tool.httpRequestDomains.length > 0}
			<BlockTitle>{m.http_requests_title()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				{#each tool.httpRequestDomains as { domain, purpose, permission } (domain)}
					<ListItem
						title={domain}
						data-testid="tool-permissions-http-request-domain"
					>
						{#snippet after()}
							<PermissionSwitch
								isGranted={permission === 'granted'}
								save={isLet =>
									saveHttpRequestDomainPermission(
										toolId,
										domain,
										isLet ? 'granted' : 'denied',
									)}
							/>
						{/snippet}
					</ListItem>
				{/each}
			</List>
		{/if}

		{#if tool.microphonePermission || tool.outsideLinksPermission}
			<BlockTitle>{m.system_permissions_title()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				{#if tool.microphonePermission}
					<ListItem
						title={m.microphone_title()}
						data-testid="tool-permissions-microphone"
					>
						{#snippet after()}
							<PermissionSwitch
								isGranted={tool.microphonePermission === 'granted'}
								save={isLet =>
									saveMicrophonePermission(
										toolId,
										isLet ? 'granted' : 'denied',
									)}
							/>
						{/snippet}
					</ListItem>
				{/if}
				{#if tool.outsideLinksPermission}
					<ListItem
						title={m.outside_links_title()}
						data-testid="tool-permissions-outside-links"
					>
						{#snippet after()}
							<PermissionSwitch
								isGranted={tool.outsideLinksPermission === 'granted'}
								save={isLet =>
									saveOutsideLinksPermission(
										toolId,
										isLet ? 'granted' : 'denied',
									)}
							/>
						{/snippet}
					</ListItem>
				{/if}
			</List>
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
</style>
