<script lang="ts">
	import { mdiPlus } from '@mdi/js';
	import { Fab, Navbar, Page, f7 } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import type { InstalledTool } from '../lib/backend';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
	import { tapHold } from '../lib/tap-hold';
	import { useSignal } from '../lib/use-signal';

	let { f7router }: { f7router: { navigate: (url: string) => void } } =
		$props();

	const tools = useSignal(() => backend.tools.value);

	function offerToolActions(tool: InstalledTool) {
		f7.actions
			.create({
				buttons: [
					[
						{ text: tool.name, label: true },
						{
							text: m.tool_share(),
							onClick: () => share(tool),
						},
						{
							text: m.tool_edit(),
							onClick: () => f7router.navigate(`/obrador/${tool.id}/`),
						},
						{
							text: m.tool_delete(),
							color: 'red',
							onClick: () => confirmDelete(tool),
						},
					],
					[{ text: m.cancel() }],
				],
			})
			.open();
	}

	async function share(tool: InstalledTool) {
		const sharing = f7.dialog.preloader(m.share_preparing());
		try {
			const link = await backend.shareTool(tool.id);
			sharing.close();
			if (navigator.share) {
				await navigator.share({ title: tool.name, url: link });
				return;
			}
			await navigator.clipboard?.writeText(link).catch(() => {});
			f7.dialog.alert(link, m.share_link_copied());
		} catch (error) {
			sharing.close();
			f7.dialog.alert(
				error instanceof Error ? error.message : String(error),
				m.share_failed(),
			);
		}
	}

	function confirmDelete(tool: InstalledTool) {
		f7.dialog.confirm(
			m.tool_delete_confirm({ name: tool.name }),
			m.tool_delete(),
			() => backend.deleteTool(tool.id),
		);
	}
</script>

<Page name="launcher" data-testid="launcher-page">
	<Navbar title={m.launcher_title()} />

	{#if $tools.length === 0}
		<p class="empty" data-testid="launcher-empty">{m.launcher_empty()}</p>
	{/if}

	<div class="grid">
		{#each $tools as tool (tool.id)}
			<button
				type="button"
				class="tile"
				data-testid="tool-tile"
				onclick={() => f7router.navigate(`/tool/${tool.id}/`)}
				use:tapHold={() => offerToolActions(tool)}
				oncontextmenu={event => {
					event.preventDefault();
					offerToolActions(tool);
				}}
			>
				<img src={backend.toolUrl(tool.id, 'icon.svg')} alt="" />
				<span>{tool.name}</span>
			</button>
		{/each}
	</div>

	<Fab
		position="center-bottom"
		onclick={() => f7router.navigate('/create/')}
		data-testid="launcher-create"
		aria-label={m.launcher_create()}
	>
		<MdiIcon path={mdiPlus} size={32} />
	</Fab>
</Page>

<style>
	.empty {
		text-align: center;
		margin-block-start: 30vh;
		opacity: 0.6;
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
		gap: 20px 12px;
		padding: 20px 16px 120px;
	}

	.tile {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		border: 0;
		padding: 0;
		background: none;
		color: inherit;
		font: inherit;
		font-size: 12px;
	}

	.tile img {
		width: 64px;
		height: 64px;
		border-radius: 16px;
	}

	.tile span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
