<script lang="ts">
	import {
		mdiDeleteOutline,
		mdiCogOutline,
		mdiPencilOutline,
		mdiShareVariantOutline,
		mdiUpdate,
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
	import {
		isFirstStepDone,
		markFirstStepDone,
	} from '../../lib/first-steps.svelte';
	import { installFromFile } from '../../lib/links';
	import { m } from '../../lib/paraglide/messages.js';
	import { type Tool, toolQueries } from '../../lib/queries/tools';
	import { showTool } from '../../lib/show-tool';
	import { tapHold } from '../../lib/tap-hold';
	import {
		deleteTool,
		editTool,
		shareTool,
		showToolManagement,
	} from '../../lib/tool-actions';

	const installed = createQuery(() => toolQueries.inLauncher());

	// On the first tool, until its menu has been opened: that is the part
	// nobody finds alone.
	const isToolHintShown = $derived(
		installed.data?.length === 1 && !isFirstStepDone('openAToolsMenu'),
	);

	let toolOfTheMenu = $state<Tool>();
	const menuRequests = createQuery(() => ({
		...toolQueries.changeRequestsToAnswer(toolOfTheMenu?.id ?? ''),
		enabled: toolOfTheMenu !== undefined,
	}));

	let tileOfTheMenu: HTMLElement | undefined;

	function offerToolActions(tool: Tool, tile: EventTarget | null) {
		markFirstStepDone('openAToolsMenu');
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
		<div class="place">
			<button
				type="button"
				class="tile"
				data-testid="tool-tile"
				onclick={() => showTool(tool.id)}
				use:tapHold={event => offerToolActions(tool, event.currentTarget)}
				oncontextmenu={event => {
					event.preventDefault();
					offerToolActions(tool, event.currentTarget);
				}}
			>
				<span class="icon">
					{#if isToolHintShown}<span class="next-step-halo tool-halo"
						></span>{/if}
					<span class="face ripple">
						{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
					</span>
					{#if tool.customization === 'diverged'}
						<span class="diverged" data-testid="tool-tile-diverged"
							><MdiIcon path={mdiUpdate} size={14} /></span
						>
					{/if}
				</span>
				<span class="name">{tool.name}</span>
			</button>
			{#if isToolHintShown}
				<div class="tool-hint" data-testid="tool-hint">
					<div class="bubble">
						<p><b>{m.tool_hint_tap()}</b> {m.tool_hint_tap_opens()}</p>
						<p><b>{m.tool_hint_hold()}</b> {m.tool_hint_hold_offers()}</p>
					</div>
				</div>
			{/if}
		</div>
	{/each}
</div>

<!-- Handlers go in as onClick: an onclick would also land on the list
	     item, and run twice. -->
<Popover class="tool-menu" onPopoverOpen={growFromTile}>
	<List>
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
			title={m.tool_share()}
			data-testid="tool-menu-share"
			onClick={() => toolOfTheMenu && shareTool(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiShareVariantOutline} size={22} />
			{/snippet}
		</ListItem>
		<!-- Everything else, and the changes suggested, are on its page. -->
		<ListItem
			link="#"
			noChevron
			popoverClose
			title={m.tool_manage()}
			after={menuRequests.data?.length
				? String(menuRequests.data.length)
				: undefined}
			data-testid="tool-menu-manage"
			onClick={() => toolOfTheMenu && showToolManagement(toolOfTheMenu)}
		>
			{#snippet media()}
				<MdiIcon path={mdiCogOutline} size={22} />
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

	.place {
		position: relative;
	}

	.tile {
		width: 100%;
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

	/* Only its glow, from under the icon: a ring would run into the name. */
	.tool-halo {
		inset: 0;
		border: 0;
		border-radius: 16px;
	}

	/* Over the page, as the menu it tells of. As wide as the tool's place, for
	   its arrow to point at the middle of the tool. */
	.tool-hint {
		--hint-color: #fff;
		position: absolute;
		top: calc(100% + 14px);
		inset-inline: 0;
		z-index: 1;
		filter: drop-shadow(0 0 1px rgb(0 0 0 / 25%))
			drop-shadow(0 4px 12px rgb(0 0 0 / 16%));
		pointer-events: none;
	}

	:global(.dark) .tool-hint {
		--hint-color: #2c2c2e;
	}

	:global(.md.dark) .tool-hint {
		--hint-color: var(--f7-md-surface-5);
	}

	.tool-hint::before {
		content: '';
		position: absolute;
		top: -6px;
		left: calc(50% - 8px);
		width: 16px;
		height: 16px;
		border-radius: 3px;
		background: var(--hint-color);
		transform: rotate(45deg);
	}

	.bubble {
		position: relative;
		box-sizing: border-box;
		width: max-content;
		max-width: calc(100vw - 2 * var(--f7-block-padding-horizontal));
		padding: 14px 18px;
		border-radius: 16px;
		background: var(--hint-color);
		color: var(--f7-text-color);
		font-size: 16px;
		line-height: 1.35;
	}

	.bubble p {
		margin: 0;
	}

	.bubble p + p {
		margin-top: 8px;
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

	.tile .diverged {
		position: absolute;
		top: -6px;
		right: -6px;
		display: grid;
		place-items: center;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		background: var(--f7-theme-color);
		color: var(--f7-md-on-primary, #fff);
		/* Apart from the icon under it, whatever its colours. */
		box-shadow: 0 0 0 2px var(--f7-page-bg-color);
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
