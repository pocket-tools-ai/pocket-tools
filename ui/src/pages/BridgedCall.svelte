<script lang="ts">
	import { createQuery } from '@tanstack/svelte-query';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Navbar,
		Page,
		Toggle,
		theme,
	} from 'framework7-svelte';

	import BridgedCallHint from '../lib/BridgedCallHint.svelte';
	import { type WithWhatChanged, commands } from '../lib/bindings';
	import { alertOnFailure } from '../lib/dialogs';
	import { bridgedCallTitle } from '../lib/bridged-call-title';
	import { m } from '../lib/paraglide/messages.js';
	import { mutate } from '../lib/queries/client';
	import { toolQueries } from '../lib/queries/tools';

	// Which tools may answer one of the functions a tool calls. What is
	// touched is saved as it is touched.

	let {
		f7route,
	}: { f7route: { params: { toolId: string; functionHash: string } } } =
		$props();

	const { toolId, functionHash } = $derived(f7route.params);
	const installed = createQuery(() => toolQueries.installed());
	const ofEveryCall = createQuery(() =>
		toolQueries.bridgedCallPermissions(toolId),
	);
	const permissions = $derived(
		ofEveryCall.data?.find(call => call.functionHash === functionHash),
	);
	const targets = $derived(
		(permissions?.targets ?? []).map(({ toolId, permission }) => ({
			tool: installed.data?.find(({ id }) => id === toolId),
			toolId,
			permission,
		})),
	);
	const savedAsGranted = $derived(
		targets.filter(({ permission }) => permission === 'granted'),
	);

	// What the person sees at once, until it is saved.
	let granted = $derived(savedAsGranted.map(({ toolId }) => toolId));
	let preferred = $derived(permissions?.preferred ?? null);
	let saving = $state(false);
	/** A switch keeps where it was moved to: they are drawn again when that
	 * was not saved, so that none says what is not so. */
	let timesNotSaved = $state(0);

	const grantedTargets = $derived(
		targets.filter(({ toolId }) => granted.includes(toolId)),
	);

	async function save(change: Promise<WithWhatChanged<null>>) {
		saving = true;
		const saved = await alertOnFailure(
			m.bridged_call_save_failed(),
			async () => {
				await mutate(change);
				return true;
			},
		);
		granted = savedAsGranted.map(({ toolId }) => toolId);
		preferred = permissions?.preferred ?? null;
		if (!saved) timesNotSaved += 1;
		saving = false;
	}

	function setGranted(changed: string, isGranted: boolean) {
		if (granted.includes(changed) === isGranted) return;
		granted = isGranted
			? [...granted, changed]
			: granted.filter(id => id !== changed);
		// Those not decided yet stay so: they are asked about when called.
		const denied = targets
			.filter(
				({ toolId, permission }) => permission !== null || toolId === changed,
			)
			.map(({ toolId }) => toolId)
			.filter(id => !granted.includes(id));
		void save(
			commands.setBridgedCallPermissions(toolId, functionHash, granted, denied),
		);
	}

	function savePreferredTarget(target: string) {
		if (preferred === target) return;
		preferred = target;
		void save(
			commands.setPreferredBridgedCallTarget(toolId, functionHash, target),
		);
	}
</script>

<Page name="bridged-call" data-testid="bridged-call-page">
	<Navbar
		title={permissions && bridgedCallTitle(permissions, installed.data)}
		backLink
		transparent={!theme.ios}
	/>

	{#if permissions}
		{#key timesNotSaved}
			<BlockTitle>{m.bridged_call_targets()}</BlockTitle>
			<List insetIos strongIos dividersIos>
				{#each targets as { tool, toolId } (toolId)}
					<ListItem title={tool?.name} data-testid="bridged-call-target">
						{#snippet media()}
							{#if tool?.iconUrl}<img
									class="icon"
									src={tool.iconUrl}
									alt=""
								/>{/if}
						{/snippet}
						{#snippet after()}
							<Toggle
								checked={granted.includes(toolId)}
								disabled={saving}
								onToggleChange={isGranted => setGranted(toolId, isGranted)}
							/>
						{/snippet}
					</ListItem>
				{/each}
			</List>
			<BlockFooter>
				<BridgedCallHint
					{permissions}
					targetNames={grantedTargets.map(({ tool }) => tool?.name ?? '')}
				/>
			</BlockFooter>

			{#if grantedTargets.length > 1}
				<BlockTitle>{m.bridged_call_preferred()}</BlockTitle>
				<List insetIos strongIos dividersIos>
					{#each grantedTargets as { tool, toolId } (toolId)}
						<ListItem
							radio
							name="preferred"
							title={tool?.name}
							checked={preferred === toolId}
							disabled={saving}
							onChange={() => savePreferredTarget(toolId)}
							data-testid="bridged-call-preferred"
						/>
					{/each}
				</List>
			{/if}
		{/key}
	{/if}
</Page>

<style>
	.icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}
</style>
