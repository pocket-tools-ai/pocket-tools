<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import { List, ListItem, Navbar, Page, theme } from 'framework7-svelte';

	import PermissionSwitch from '../lib/PermissionSwitch.svelte';
	import { doneOrAlert } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import {
		identityQueries,
		saveIdentityPermission,
	} from '../lib/queries/identity';
	import { toolQueries } from '../lib/queries/tools';

	const installed = createQuery(() => toolQueries.installed());
	const permissions = createQuery(() => identityQueries.permissions());
	const toolsThatAsked = $derived(
		(permissions.data ?? []).map(({ toolId, permission }) => ({
			toolId,
			maySeeIt: permission === 'granted',
			tool: installed.data?.find(({ id }) => id === toolId),
		})),
	);

	const letToolSeeIt = (toolId: string, maySeeIt: boolean) =>
		doneOrAlert(m.identity_save_failed(), () =>
			saveIdentityPermission(toolId, maySeeIt ? 'granted' : 'denied'),
		);
</script>

<Page name="identity-permissions" data-testid="identity-permissions-page">
	<Navbar title={m.identity_seen_by()} backLink transparent={!theme.ios} />

	<List insetIos strongIos dividersIos>
		{#each toolsThatAsked as { toolId, maySeeIt, tool } (toolId)}
			<ListItem title={tool?.name} data-testid="identity-seen-by">
				{#snippet media()}
					{#if tool?.iconUrl}<img
							class="tool-icon"
							src={tool.iconUrl}
							alt=""
						/>{/if}
				{/snippet}
				{#snippet after()}
					<PermissionSwitch
						isGranted={maySeeIt}
						save={now => letToolSeeIt(toolId, now)}
					/>
				{/snippet}
			</ListItem>
		{/each}
	</List>
</Page>

<style>
	.tool-icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
