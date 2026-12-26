<script lang="ts">
	import {
		mdiDeleteOutline,
		mdiCogOutline,
		mdiPencilOutline,
		mdiPlus,
		mdiShareVariantOutline,
		mdiViewGridPlusOutline,
	} from '@mdi/js';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		BlockFooter,
		BlockTitle,
		Link,
		List,
		ListItem,
		NavRight,
		Navbar,
		Page,
		Popover,
		f7,
		theme,
	} from 'framework7-svelte';

	import { createQuery } from '@tanstack/svelte-query';

	import Avatar from '../lib/Avatar.svelte';
	import MdiIcon from '../lib/MdiIcon.svelte';
	import ChangeRequestsBadge from '../lib/ChangeRequestsBadge.svelte';
	import { commands } from '../lib/bindings';
	import { alertOnFailure } from '../lib/dialogs';
	import { installFromFile } from '../lib/links';
	import { m } from '../lib/paraglide/messages.js';
	import {
		type InstalledTools,
		type Tool,
		toolQueries,
	} from '../lib/queries/tools';
	import { showEditor } from '../lib/show-editor';
	import { showTool } from '../lib/show-tool';
	import { tapHold } from '../lib/tap-hold';
	import {
		deleteTool,
		editTool,
		shareTool,
		showToolManagement,
	} from '../lib/tool-actions';

	const installed = createQuery(() => ({
		...toolQueries.installed(),
		// Who the person is opens from their picture.
		select: (tools: InstalledTools) =>
			tools.filter(tool => !tool.isIdentityTool),
	}));

	let toolOfTheMenu = $state<Tool>();
	const menuRequests = createQuery(() => ({
		...toolQueries.changeRequestsToAnswer(toolOfTheMenu?.id ?? ''),
		enabled: toolOfTheMenu !== undefined,
	}));

	let tileOfTheMenu: HTMLElement | undefined;

	function offerToolActions(tool: Tool, tile: EventTarget | null) {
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

	/** A tool is made in the tool editor, by talking: it begins there from
	 * nothing, under a name that holds its place until it has one. */
	async function openEditorForNewTool() {
		const opened = await alertOnFailure(m.editor_open_failed(), () =>
			commands.createInEditor(m.editor_new_tool_name()),
		);
		if (opened) showEditor(opened);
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

<!-- The tool menu goes with the launcher: in Material it has no backdrop, and
     + could open the editor under it. -->
<Page
	name="launcher"
	data-testid="launcher-page"
	onPageBeforeOut={() => f7.popover.close('.tool-menu')}
>
	<Navbar title={m.launcher_title()} transparent={!theme.ios}>
		<NavRight>
			<Link
				iconOnly
				href="/account/"
				data-testid="launcher-account"
				aria-label={m.account_title()}
			>
				<Avatar size={28} />
			</Link>
			{#if theme.ios}
				<Link
					iconOnly
					onclick={openEditorForNewTool}
					data-testid="launcher-make"
					aria-label={m.launcher_make()}
				>
					<MdiIcon path={mdiPlus} size={28} />
				</Link>
			{/if}
		</NavRight>
	</Navbar>

	<!-- Framework7's Fab calls its onclick three times for one tap, and
	     takes no other click handler. -->
	{#if !theme.ios}
		<div class="fab fab-right-bottom" data-f7-slot="fixed">
			<a
				href="#create"
				onclick={event => {
					event.preventDefault();
					openEditorForNewTool();
				}}
				data-testid="launcher-make"
				aria-label={m.launcher_make()}
			>
				<MdiIcon path={mdiPlus} />
			</a>
		</div>
	{/if}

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
					{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
					<ChangeRequestsBadge toolId={tool.id} />
				</span>
				<span class="name">{tool.name}</span>
			</button>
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
</Page>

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

	.tile .icon {
		position: relative;
		width: 64px;
		height: 64px;
	}

	.tile img {
		width: 64px;
		height: 64px;
		border-radius: 16px;
	}

	.tile .name {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.drop {
		position: absolute;
		inset: 12px;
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
</style>
