<script lang="ts">
	import { mdiPlus, mdiViewGridPlusOutline } from '@mdi/js';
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
	import type { ChangeRequest, Tool, ToolStatus } from '../lib/backend';
	import { offerToCopy } from '../lib/copyable-dialog';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
	import { openShareSheet } from '../lib/share-sheet';
	import { showTool } from '../lib/show-tool';
	import { tapHold } from '../lib/tap-hold';
	import { useSignal } from '../lib/use-signal';

	const tools = useSignal(() => backend.tools.value);

	let toolOfTheMenu = $state<Tool>();
	let statusOfTheMenu = $state<ToolStatus>();

	function offerToolActions(tool: Tool, tile: EventTarget | null) {
		toolOfTheMenu = tool;
		statusOfTheMenu = undefined;
		f7.popover.open('.tool-menu', tile as HTMLElement);
		// The menu shares, edits and deletes meanwhile, and without it.
		backend
			.toolStatus(tool.id)
			.then(status => {
				if (toolOfTheMenu === tool) statusOfTheMenu = status;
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
		const opening = f7.dialog.preloader(m.editor_opening());
		try {
			const editorId = await backend.openEditor(tool.id);
			showEditor(editorId, tool.name);
		} catch (error) {
			f7.dialog.alert(escapeHtml(String(error)), m.editor_open_failed());
		} finally {
			opening.close();
		}
	}

	/** A tool is made in the tool editor, by talking: it begins there from
	 * nothing but a name. */
	function createByTalking() {
		f7.dialog.prompt(
			m.launcher_create_name(),
			m.launcher_make(),
			async typed => {
				const name = typed.trim();
				if (!name) return;
				try {
					const editorId = await backend.createInEditor(name);
					showEditor(editorId, name, true);
				} catch (error) {
					f7.dialog.alert(escapeHtml(String(error)), m.editor_open_failed());
				}
			},
		);
	}

	/** A new tool of this device's from this one, under a name of its own. */
	function cloneTool(tool: Tool) {
		f7.dialog.prompt(
			m.tool_clone_name(),
			m.tool_clone(),
			async name => {
				if (!name.trim()) return;
				const cloning = f7.dialog.preloader(m.tool_cloning());
				try {
					await backend.cloneTool(tool.id, name);
					f7.toast.show({ text: m.tool_cloned(), closeTimeout: 2000 });
				} catch (error) {
					f7.dialog.alert(escapeHtml(String(error)), m.tool_clone_failed());
				} finally {
					cloning.close();
				}
			},
			undefined,
			m.tool_clone_default({ name: tool.name }),
		);
	}

	/** What people asked the author to change, each to accept or leave. */
	async function offerChangeRequests(tool: Tool) {
		const requests = await backend.changeRequests(tool.id);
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
		f7.dialog.confirm(
			summary + accept + outdated,
			escapeHtml(tool.name),
			async () => {
				const accepting = f7.dialog.preloader(m.tool_editing());
				try {
					await backend.acceptChangeRequest(tool.id, request.hash);
					f7.toast.show({
						text: m.tool_change_request_accepted(),
						closeTimeout: 2000,
					});
				} catch (error) {
					f7.dialog.alert(
						escapeHtml(String(error)),
						m.tool_change_request_failed(),
					);
				} finally {
					accepting.close();
				}
			},
		);
	}

	/** Hands the tool to the mailbox, then offers its link to copy or to scan,
	 * with how to pass it on, and on a phone to hand to the system's share
	 * sheet: Android's WebView has no `navigator.share`. */
	async function share(tool: Tool) {
		const sharing = f7.dialog.preloader(m.tool_sharing());
		let link: string;
		try {
			link = await backend.shareTool(tool.id);
		} catch (error) {
			f7.dialog.alert(escapeHtml(String(error)), m.tool_share_failed());
			return;
		} finally {
			sharing.close();
		}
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
			/>
			<ListItem
				link="#"
				noChevron
				popoverClose
				title={m.tool_edit()}
				data-testid="tool-menu-edit"
				onClick={() => toolOfTheMenu && openEditor(toolOfTheMenu)}
			/>
			<ListItem
				link="#"
				noChevron
				popoverClose
				title={m.tool_clone()}
				data-testid="tool-menu-clone"
				onClick={() => toolOfTheMenu && cloneTool(toolOfTheMenu)}
			/>
			{#if statusOfTheMenu?.author && statusOfTheMenu.openChangeRequests > 0}
				<ListItem
					link="#"
					noChevron
					popoverClose
					title={m.tool_change_requests({
						count: statusOfTheMenu.openChangeRequests,
					})}
					data-testid="tool-menu-change-requests"
					onClick={() => toolOfTheMenu && offerChangeRequests(toolOfTheMenu)}
				/>
			{/if}
			<ListItem
				link="#"
				noChevron
				popoverClose
				data-testid="tool-menu-delete"
				onClick={() => toolOfTheMenu && confirmDelete(toolOfTheMenu)}
			>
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
