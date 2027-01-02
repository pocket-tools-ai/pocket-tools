<script lang="ts">
	import {
		mdiAccountMultipleOutline,
		mdiAccountPlusOutline,
		mdiCallMerge,
		mdiDeleteOutline,
		mdiExclamationThick,
		mdiPencilOutline,
		mdiShieldLockOutline,
		mdiPlusBoxMultipleOutline,
		mdiViewGridPlusOutline,
	} from '@mdi/js';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		BlockFooter,
		BlockTitle,
		List,
		ListItem,
		Popover,
		f7,
	} from 'framework7-svelte';

	import { createQuery } from '@tanstack/svelte-query';

	import MdiIcon from '../../lib/MdiIcon.svelte';
	import { closeExplanation } from '../../lib/first-steps.svelte';
	import { installFromFile } from '../../lib/links';
	import { m } from '../../lib/paraglide/messages.js';
	import {
		type InstalledTools,
		type Tool,
		toolQueries,
	} from '../../lib/queries/tools';
	import { showTool } from '../../lib/show-tool';
	import { tapHold } from '../../lib/tap-hold';
	import {
		cloneTool,
		deleteTool,
		editTool,
		mergeVersions,
		showAuthors,
		showInvite,
		showToolPermissions,
	} from '../../lib/tool-actions';

	/** While the first tool's hint shows it over the page instead. */
	let { isFirstToolLifted }: { isFirstToolLifted: boolean } = $props();

	const installed = createQuery(() => toolQueries.inLauncher());
	const broken = createQuery(() => toolQueries.broken());
	const brokenIds = $derived(
		new Set((broken.data ?? []).map(({ toolId }) => toolId)),
	);

	function openTool(tool: Tool) {
		// On a computer it opens in a window of its own, and this one stays.
		closeExplanation();
		showTool(tool.id);
	}

	let toolOfTheMenu = $state<InstalledTools[number]>();

	let tileOfTheMenu: HTMLElement | undefined;

	function offerToolActions(
		tool: InstalledTools[number],
		tile: EventTarget | null,
	) {
		closeExplanation();
		toolOfTheMenu = tool;
		tileOfTheMenu = tile as HTMLElement;
		f7.popover.open('.tool-menu', tileOfTheMenu);
	}

	// The menu grows out of the tool it is for: Framework7 grows it from its
	// own middle, wherever the tool is.
	function growFromTile(menu?: { el: HTMLElement }) {
		if (!menu || !tileOfTheMenu) return;
		const tile = tileOfTheMenu.getBoundingClientRect();
		const menuLeft = parseFloat(menu.el.style.left) || 0;
		const x = tile.left + tile.width / 2 - menuLeft;
		const y = menu.el.classList.contains('popover-on-top') ? '100%' : '0';
		menu.el.style.transformOrigin = `${x}px ${y}`;
	}

	// What its badge says, which only shows.
	function tileLabel(
		{ name, hasVersionsToMerge }: InstalledTools[number],
		isBroken: boolean,
	) {
		if (isBroken) return m.tool_broken_tile({ name });
		return hasVersionsToMerge ? m.tool_merge_tile({ name }) : null;
	}

	const isToolFile = (path: string) => path.endsWith('.tool');

	// Tool files dragged onto the window, on desktops.
	let dropping = $state(false);
	$effect(() => {
		const stopListening = getCurrentWebview().onDragDropEvent(({ payload }) => {
			if (payload.type === 'enter') dropping = payload.paths.some(isToolFile);
			if (payload.type === 'leave') dropping = false;
			if (payload.type === 'drop') {
				dropping = false;
				const toolFiles = payload.paths.filter(isToolFile);
				if (toolFiles.length === 0)
					f7.dialog.alert(m.launcher_drop_not_a_tool());
				toolFiles.forEach(installFromFile);
			}
		});
		return () => {
			stopListening.then(stop => stop());
		};
	});
</script>

{#if installed.data?.length === 0}
	<div class="empty" data-testid="launcher-empty">
		<div class="empty-icon">
			<MdiIcon path={mdiViewGridPlusOutline} size={72} />
		</div>
		<BlockTitle large>{m.launcher_empty_title()}</BlockTitle>
		<BlockFooter>{m.launcher_empty_hint()}</BlockFooter>
	</div>
{/if}

<div class="grid">
	{#each installed.data ?? [] as tool (tool.id)}
		{@const isBroken = brokenIds.has(tool.id)}
		<button
			type="button"
			class="tile"
			class:broken={isBroken}
			aria-label={tileLabel(tool, isBroken)}
			class:lifted={isFirstToolLifted}
			data-testid="tool-tile"
			onclick={() => openTool(tool)}
			use:tapHold={event => offerToolActions(tool, event.currentTarget)}
			oncontextmenu={event => {
				event.preventDefault();
				offerToolActions(tool, event.currentTarget);
			}}
		>
			<span class="icon">
				<span class="face ripple">
					{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				</span>
				{#if isBroken}
					<span class="tile-badge" data-testid="tool-tile-broken"
						><MdiIcon path={mdiExclamationThick} size={14} /></span
					>
				{:else if tool.hasVersionsToMerge}
					<span class="tile-badge to-merge" data-testid="tool-tile-to-merge"
						><MdiIcon path={mdiCallMerge} size={14} /></span
					>
				{/if}
			</span>
			<span class="name">{tool.name}</span>
		</button>
	{/each}
</div>

<!-- Handlers go in as onClick: an onclick would also land on the list
	     item, and run twice. -->
<Popover class="tool-menu" onPopoverOpen={growFromTile}>
	<List>
		{#if toolOfTheMenu?.hasVersionsToMerge}
			<ListItem
				link="#"
				noChevron
				popoverClose
				title={m.tool_merge()}
				data-testid="tool-menu-merge"
				onClick={() => toolOfTheMenu && mergeVersions(toolOfTheMenu)}
			>
				{#snippet media()}
					<MdiIcon path={mdiCallMerge} size={22} />
				{/snippet}
			</ListItem>
		{/if}
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_invite()}
			data-testid="tool-menu-invite"
			onClick={() => toolOfTheMenu && showInvite(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiAccountPlusOutline} size={22} />
			{/snippet}
		</ListItem>
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_edit()}
			data-testid="tool-menu-edit"
			onClick={() => toolOfTheMenu && editTool(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiPencilOutline} size={22} />
			{/snippet}
		</ListItem>
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_clone()}
			data-testid="tool-menu-clone"
			onClick={() => toolOfTheMenu && cloneTool(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiPlusBoxMultipleOutline} size={22} />
			{/snippet}
		</ListItem>
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_authors()}
			data-testid="tool-menu-authors"
			onClick={() => toolOfTheMenu && showAuthors(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiAccountMultipleOutline} size={22} />
			{/snippet}
		</ListItem>
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_permissions()}
			data-testid="tool-menu-permissions"
			onClick={() => toolOfTheMenu && showToolPermissions(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiShieldLockOutline} size={22} />
			{/snippet}
		</ListItem>
		<ListItem
			link="#"
			noChevron
			popoverClose
			data-testid="tool-menu-delete"
			onClick={() => toolOfTheMenu && deleteTool(toolOfTheMenu)}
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
</Popover>

{#if dropping}
	<div class="drop" data-testid="launcher-drop">{m.launcher_drop()}</div>
{/if}

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		margin-block-start: 18vh;
	}

	.empty-icon {
		display: grid;
		place-items: center;
		width: 136px;
		height: 136px;
		border-radius: 50%;
		background: rgb(from var(--f7-theme-color) r g b / 12%);
		color: var(--f7-text-color);
	}

	/* Material colours a block's title as the theme: here it is what the
	   screen says, in the page's own text colour. */
	.empty :global(.block-title) {
		color: var(--f7-text-color);
	}

	.empty :global(.block-footer) {
		max-width: 28ch;
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
		gap: 20px 12px;
		padding: 20px var(--f7-block-padding-horizontal);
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

	/* Not there to be seen twice, but there to be tapped. */
	.tile.lifted {
		opacity: 0;
	}

	.tile .icon {
		position: relative;
		width: 64px;
		height: 64px;
	}

	/* A tap shades the icon, as launchers do: Framework7's ripple takes the
	   nearest `.ripple`, and the badge stays outside what clips it. */
	.tile .face {
		position: relative;
		display: block;
		width: 64px;
		height: 64px;
		border-radius: 16px;
		overflow: hidden;
	}

	.tile img {
		display: block;
		width: 64px;
		height: 64px;
	}

	/* Also when the tool doesn't say its icon. */
	.tile.broken .face {
		background: rgb(from var(--f7-text-color) r g b / 12%);
	}

	.tile.broken img {
		filter: grayscale(1);
		opacity: 0.45;
	}

	.tile .tile-badge {
		position: absolute;
		top: -6px;
		right: -6px;
		display: grid;
		place-items: center;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		background: var(--f7-color-red);
		color: #fff;
		/* Apart from the icon under it, whatever its colours. */
		box-shadow: 0 0 0 2px var(--f7-page-bg-color);
	}

	/* It works: there is only something to do. */
	.tile .tile-badge.to-merge {
		background: var(--f7-color-orange);
	}

	.tile .name {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	/* Over what shows of the page, clear of its bars: the scrolling area it is
	   in runs under them. */
	.drop {
		position: fixed;
		inset: calc(var(--f7-navbar-height) + var(--f7-safe-area-top) + 12px) 12px
			calc(var(--f7-toolbar-height) + var(--f7-safe-area-bottom) + 12px);
		z-index: 20;
		display: grid;
		place-items: center;
		border: 2px dashed var(--f7-theme-color);
		border-radius: 24px;
		background: rgb(from var(--f7-theme-color) r g b / 12%);
		color: var(--f7-theme-color);
		font-weight: 600;
		pointer-events: none;
	}

	/* Beside the side rail Home has there, with no bar at the bottom. */
	@media (min-width: 960px) {
		.drop {
			left: calc(var(--home-rail-width) + 12px);
			bottom: calc(var(--f7-safe-area-bottom) + 12px);
		}
	}
</style>
