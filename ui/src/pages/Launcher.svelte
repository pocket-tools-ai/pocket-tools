<script lang="ts">
	import {
		mdiContentCopy,
		mdiContentSaveOutline,
		mdiDeleteOutline,
		mdiInboxArrowDownOutline,
		mdiPencilOutline,
		mdiPlus,
		mdiSendClockOutline,
		mdiShareVariantOutline,
		mdiViewGridPlusOutline,
	} from '@mdi/js';
	import { save } from '@tauri-apps/plugin-dialog';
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

	import MdiIcon from '../lib/MdiIcon.svelte';
	import type { Tool } from '../lib/backend';
	import { offerToCopy } from '../lib/copyable-dialog';
	import { orTellWhy, toast, withPreloader } from '../lib/dialogs';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
	import { openShareSheet } from '../lib/share-sheet';
	import { showEditor } from '../lib/show-editor';
	import { showTool } from '../lib/show-tool';
	import { tapHold } from '../lib/tap-hold';
	import { useSignal } from '../lib/use-signal';

	const tools = useSignal(() => backend.tools.value);
	const changeRequests = useSignal(() => backend.changeRequests.value);

	let toolOfTheMenu = $state<Tool>();
	const requestsOfTheMenu = $derived(
		toolOfTheMenu && $changeRequests[toolOfTheMenu.id],
	);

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

	/** Opens the tool in the tool editor, to change it by talking. Anyone
	 * but its author suggests what they change there. */
	async function openEditor(tool: Tool) {
		const editorId = await orTellWhy(m.editor_open_failed(), () =>
			backend.openEditor(tool.id),
		);
		const suggest = !$changeRequests[tool.id]?.isAuthor;
		if (editorId) showEditor(editorId, tool.name, { suggest });
	}

	function showChangeRequests(tool: Tool) {
		f7.views.main.router.navigate(`/change-requests/${tool.id}/`);
	}

	/** A tool is made in the tool editor, by talking: it begins there from
	 * nothing, under a name that holds its place until it has one. */
	async function createByTalking() {
		const name = m.editor_new_tool_name();
		const editorId = await orTellWhy(m.editor_open_failed(), () =>
			backend.createInEditor(name),
		);
		if (editorId) showEditor(editorId, name, { fresh: true });
	}

	/** A new tool of this device's from this one, under a name of its own. */
	function cloneTool(tool: Tool) {
		f7.dialog.prompt(
			m.tool_clone_name(),
			m.tool_clone(),
			async name => {
				if (!name.trim()) return;
				await withPreloader(
					m.tool_cloning(),
					m.tool_clone_failed(),
					async () => {
						await backend.cloneTool(tool.id, name);
						toast(m.tool_cloned());
					},
				);
			},
			undefined,
			m.tool_clone_default({ name: tool.name }),
		);
	}

	/** Hands the tool to the relay, then offers its link to copy or to scan,
	 * with how to pass it on, and on a phone to hand to the system's share
	 * sheet: Android's WebView has no `navigator.share`. */
	async function share(tool: Tool) {
		const link = await withPreloader(
			m.tool_sharing(),
			m.tool_share_failed(),
			() => backend.shareTool(tool.id),
		);
		if (!link) return;
		const isPhone = f7.device.android || f7.device.ios;
		offerToCopy({
			title: m.tool_share_title({ name: tool.name }),
			explanation: m.tool_share_explanation(),
			copyable: link,
			scannable: true,
			buttons: isPhone
				? [
						{
							text: m.tool_share_sheet(),
							strong: true,
							onClick: () => {
								openShareSheet(link).catch(error =>
									f7.dialog.alert(
										escapeHtml(String(error)),
										m.tool_share_failed(),
									),
								);
							},
						},
					]
				: [],
		});
	}

	/** Saves the tool as a `.tool` file, which another computer opens with
	 * the app; nothing is uploaded. */
	async function saveAsFile(tool: Tool) {
		const path = await save({
			defaultPath: `${tool.name}.tool`,
			filters: [{ name: m.tool_file_kind(), extensions: ['tool'] }],
		});
		if (!path) return;
		await backend.saveToolFile(tool.id, path);
		toast(m.tool_saved_file());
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
				toolFiles.forEach(installFrom);
			}
		});
		return () => {
			stopListening.then(stop => stop());
		};
	});

	function confirmDelete(tool: Tool) {
		f7.dialog.confirm(
			m.tool_delete_confirm({ name: escapeHtml(tool.name) }),
			m.tool_delete(),
			() => backend.deleteTool(tool.id),
		);
	}
</script>

<!-- The tool menu goes with the launcher: in Material it has no backdrop, and
     + could open the editor under it. -->
<Page
	name="launcher"
	data-testid="launcher-page"
	onPageBeforeOut={() => f7.popover.close('.tool-menu')}
>
	<Navbar title={m.launcher_title()}>
		{#if theme.ios}
			<NavRight>
				<Link
					iconOnly
					onclick={createByTalking}
					data-testid="launcher-make"
					aria-label={m.launcher_make()}
				>
					<MdiIcon path={mdiPlus} size={28} />
				</Link>
			</NavRight>
		{/if}
	</Navbar>

	<!-- Framework7's Fab calls its onclick three times for one tap, and
	     takes no other click handler. -->
	{#if !theme.ios}
		<div class="fab fab-right-bottom" data-f7-slot="fixed">
			<a
				href="#create"
				onclick={event => {
					event.preventDefault();
					createByTalking();
				}}
				data-testid="launcher-make"
				aria-label={m.launcher_make()}
			>
				<MdiIcon path={mdiPlus} />
			</a>
		</div>
	{/if}

	{#if $tools.length === 0}
		<div class="empty" data-testid="launcher-empty">
			<div class="empty-icon">
				<MdiIcon path={mdiViewGridPlusOutline} size={72} />
			</div>
			<BlockTitle large>{m.launcher_empty_title()}</BlockTitle>
			<BlockFooter>{m.launcher_empty_hint()}</BlockFooter>
		</div>
	{/if}

	<div class="grid">
		{#each $tools as tool (tool.id)}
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
					{#if $changeRequests[tool.id]?.waiting.length}
						<span class="badge color-red" data-testid="tool-tile-badge"
							>{$changeRequests[tool.id].waiting.length}</span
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
			<ListItem
				link="#"
				noChevron
				popoverClose
				title={m.tool_share()}
				data-testid="tool-menu-share"
				onClick={() => toolOfTheMenu && share(toolOfTheMenu)}
			>
				{#snippet media()}
					<MdiIcon path={mdiShareVariantOutline} size={22} />
				{/snippet}
			</ListItem>
			{#if f7.device.desktop}
				<ListItem
					link="#"
					noChevron
					popoverClose
					title={m.tool_save_file()}
					data-testid="tool-menu-save-file"
					onClick={() =>
						toolOfTheMenu &&
						saveAsFile(toolOfTheMenu).catch(error =>
							f7.dialog.alert(escapeHtml(String(error)), m.tool_save_failed()),
						)}
				>
					{#snippet media()}
						<MdiIcon path={mdiContentSaveOutline} size={22} />
					{/snippet}
				</ListItem>
			{/if}
			<ListItem
				link="#"
				noChevron
				popoverClose
				title={m.tool_edit()}
				data-testid="tool-menu-edit"
				onClick={() => toolOfTheMenu && openEditor(toolOfTheMenu)}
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
					<MdiIcon path={mdiContentCopy} size={22} />
				{/snippet}
			</ListItem>
			{#if requestsOfTheMenu?.isAuthor}
				<ListItem
					link="#"
					noChevron
					popoverClose
					title={m.tool_change_requests({
						count: requestsOfTheMenu.waiting.length,
					})}
					data-testid="tool-menu-change-requests"
					onClick={() => toolOfTheMenu && showChangeRequests(toolOfTheMenu)}
				>
					{#snippet media()}
						<MdiIcon path={mdiInboxArrowDownOutline} size={22} />
					{/snippet}
				</ListItem>
			{/if}
			{#if requestsOfTheMenu?.mine}
				<ListItem
					title={{
						waiting: m.tool_my_request_waiting(),
						accepted: m.tool_my_request_accepted(),
						declined: m.tool_my_request_declined(),
					}[requestsOfTheMenu.mine.state]}
					data-testid="tool-menu-my-request"
					data-state={requestsOfTheMenu.mine.state}
				>
					{#snippet media()}
						<MdiIcon path={mdiSendClockOutline} size={22} />
					{/snippet}
				</ListItem>
			{/if}
			<ListItem
				link="#"
				noChevron
				popoverClose
				data-testid="tool-menu-delete"
				onClick={() => toolOfTheMenu && confirmDelete(toolOfTheMenu)}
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
		color: var(--f7-theme-color);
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

	.tile .badge {
		position: absolute;
		top: -6px;
		right: -6px;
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
