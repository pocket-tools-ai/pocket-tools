<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		List,
		ListItem,
		Navbar,
		Page,
		Toggle,
		theme,
	} from 'framework7-svelte';

	import { alertOnFailure } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import {
		identityPermissionsQuery,
		saveIdentityPermission,
	} from '../lib/queries/identity';
	import { toolQueries } from '../lib/queries/tools';

	const installed = createQuery(() => toolQueries.installed());
	const permissions = createQuery(() => identityPermissionsQuery());
	const toolsThatAsked = $derived(
		(permissions.data ?? []).map(({ toolId, permission }) => ({
			toolId,
			maySeeIt: permission === 'granted',
			tool: installed.data?.find(({ id }) => id === toolId),
		})),
	);
	/** The switches are drawn again when what one was moved to was not
	 * saved. */
	let timesNotSaved = $state(0);
	let saving = $state(false);

	async function letToolSeeIt(toolId: string, maySeeIt: boolean) {
		saving = true;
		const isSaved = await alertOnFailure(m.identity_save_failed(), async () => {
			await saveIdentityPermission(toolId, maySeeIt ? 'granted' : 'denied');
			return true;
		});
		saving = false;
		if (!isSaved) timesNotSaved += 1;
	}
</script>

<Page name="identity-permissions" data-testid="identity-permissions-page">
	<Navbar title={m.identity_seen_by()} backLink transparent={!theme.ios} />

	{#key timesNotSaved}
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
						<Toggle
							checked={maySeeIt}
							disabled={saving}
							onToggleChange={now => {
								if (now !== maySeeIt) letToolSeeIt(toolId, now);
							}}
						/>
					{/snippet}
				</ListItem>
			{/each}
		</List>
	{/key}
</Page>

<style>
	.tool-icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
