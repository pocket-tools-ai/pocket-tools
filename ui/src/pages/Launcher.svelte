<script lang="ts">
	import {
		mdiContentCopy,
		mdiContentSaveOutline,
		mdiDeleteOutline,
		mdiInboxArrowDownOutline,
		mdiPencilOutline,
		mdiPlus,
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
	import type { ChangeRequest, Tool } from '../lib/backend';
	import { offerToCopy } from '../lib/copyable-dialog';
	import { toast, withPreloader } from '../lib/dialogs';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
	import { openShareSheet } from '../lib/share-sheet';
	import { showTool } from '../lib/show-tool';
	import { tapHold } from '../lib/tap-hold';
	import { useSignal } from '../lib/use-signal';

	const tools = useSignal(() => backend.tools.value);

	// Raw, so the menu can tell by identity whether a late answer is still its tool's.
	let toolOfTheMenu = $state.raw<Tool>();
	/** For the tool's author only: anyone else's list is empty. */
	let changeRequestsOfTheMenu = $state<ChangeRequest[]>([]);

	function offerToolActions(tool: Tool, tile: EventTarget | null) {
		toolOfTheMenu = tool;
		changeRequestsOfTheMenu = [];
		f7.popover.open('.tool-menu', tile as HTMLElement);
		// The menu shares, edits and deletes meanwhile, and without them.
		backend
			.changeRequests(tool.id)
			.then(requests => {
				if (toolOfTheMenu === tool) changeRequestsOfTheMenu = requests;
			})
			.catch(() => {});
	}

	/** `fresh` for a tool that begins in the editor, from nothing. */
	function showEditor(editorId: string, name: string, fresh = false) {
		const query = `name=${encodeURIComponent(name)}${fresh ? '&fresh=1' : ''}`;
		f7.views.main.router.navigate(`/editor/${editorId}/?${query}`);
	}

	/** Opens the tool in the tool editor, to change it by talking. */
	async function openEditor(tool: Tool) {
		const editorId = await withPreloader(
			m.editor_opening(),
			m.editor_open_failed(),
			() => backend.openEditor(tool.id),
		);
		if (editorId) showEditor(editorId, tool.name);
	}

	/** A tool is made in the tool editor, by talking: it begins there from
	 * nothing, under a name that holds its place until it has one. */
	async function createByTalking() {
		const name = m.editor_new_tool_name();
		const editorId = await withPreloader(
			m.editor_opening(),
			m.editor_open_failed(),
			() => backend.createInEditor(name),
		);
		if (editorId) showEditor(editorId, name, true);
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

	/** What people asked the author to change, each to accept or leave. */
	function offerChangeRequests(tool: Tool, requests: ChangeRequest[]) {
		f7.actions
			.create({
				buttons: [
					[
						{ text: escapeHtml(tool.name), label: true },
						// A stranger's words: never as markup.
						...requests.map(request => ({
							text: escapeHtml(request.summary || m.tool_edit()),
							onClick: () => confirmAccept(tool, request),
						})),
					],
					[{ text: m.cancel() }],
				],
			})
			.open();
	}

	function confirmAccept(tool: Tool, request: ChangeRequest) {
		const summary = `<p><em>${escapeHtml(request.summary)}</em></p>`;
		if (!request.acceptable) {
			f7.dialog.alert(
				summary + m.tool_change_request_unacceptable(),
				escapeHtml(tool.name),
			);
			return;
		}
		const accept = request.changesRules
			? m.tool_change_request_accept_rules()
			: m.tool_change_request_accept();
		const outdated = request.outdated
			? `<br><br>${m.tool_change_request_outdated()}`
			: '';
		f7.dialog.confirm(summary + accept + outdated, escapeHtml(tool.name), () =>
			withPreloader(
				m.tool_editing(),
				m.tool_change_request_failed(),
				async () => {
					await backend.acceptChangeRequest(tool.id, request.hash);
					toast(m.tool_change_request_accepted());
				},
			),
		);
	}

	/** Hands the tool to the mailbox, then offers its link to copy or to scan,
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

<Page name="launcher" data-testid="launcher-page">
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
				{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				<span>{tool.name}</span>
			</button>
		{/each}
	</div>

	<!-- Handlers go in as onClick: an onclick would also land on the list
	     item, and run twice. -->
	<Popover class="tool-menu">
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
			{#if changeRequestsOfTheMenu.length > 0}
				<ListItem
					link="#"
					noChevron
					popoverClose
					title={m.tool_change_requests({
						count: changeRequestsOfTheMenu.length,
					})}
					data-testid="tool-menu-change-requests"
					onClick={() =>
						toolOfTheMenu &&
						offerChangeRequests(toolOfTheMenu, changeRequestsOfTheMenu)}
				>
					{#snippet media()}
						<MdiIcon path={mdiInboxArrowDownOutline} size={22} />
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
