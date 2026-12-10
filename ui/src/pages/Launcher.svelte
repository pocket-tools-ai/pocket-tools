<script lang="ts">
	import { mdiPlus, mdiViewGridPlusOutline } from '@mdi/js';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import {
		Link,
		List,
		NavRight,
		Navbar,
		Page,
		Popover,
		f7,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import type {
		ChangeRequest,
		EditOutcome,
		Tool,
		ToolStatus,
	} from '../lib/backend';
	import { offerToCopy } from '../lib/copyable-dialog';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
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

	/** An edited zip of the tool, as a coding agent hands it back. */
	function pickToolFile(): Promise<Uint8Array | undefined> {
		return new Promise(resolve => {
			const input = document.createElement('input');
			input.type = 'file';
			input.accept = '.tool,.zip';
			input.dataset.testid = 'tool-edit-file';
			input.style.display = 'none';
			input.addEventListener('change', async () => {
				const file = input.files?.[0];
				input.remove();
				resolve(file ? new Uint8Array(await file.arrayBuffer()) : undefined);
			});
			input.addEventListener('cancel', () => {
				input.remove();
				resolve(undefined);
			});
			document.body.append(input);
			input.click();
		});
	}

	function askSummary(): Promise<string | undefined> {
		return new Promise(resolve => {
			let summary: string | undefined;
			f7.dialog
				.prompt(m.tool_edit_summary(), m.tool_edit(), typed => {
					summary = typed;
				})
				.once('closed', () => resolve(summary));
		});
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

	/** A tool that begins in the tool editor, from nothing but a name. */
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

	/** Applies an edited zip, as a coding agent elsewhere hands it back: the
	 * author's is the tool's newest version; anyone else's goes to the
	 * author. */
	async function editFromFile(tool: Tool, status: ToolStatus | undefined) {
		const zip = await pickToolFile();
		if (!zip) return;
		status ??= await backend.toolStatus(tool.id).catch(() => undefined);
		let summary = '';
		if (!status?.author) {
			const typed = await askSummary();
			if (typed === undefined) return;
			summary = typed;
		}
		const editing = f7.dialog.preloader(m.tool_editing());
		let outcome: EditOutcome;
		try {
			outcome = await backend.editTool(tool.id, zip, summary);
		} catch (error) {
			f7.dialog.alert(escapeHtml(String(error)), m.tool_edit_failed());
			return;
		} finally {
			editing.close();
		}
		const told =
			outcome.kind === 'published'
				? m.tool_edit_published()
				: outcome.applied
					? m.tool_edit_requested_applied()
					: m.tool_edit_requested_waiting();
		f7.dialog.alert(told, escapeHtml(tool.name));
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

	/** Hands the tool to the mailbox, then offers its link: on a desktop to
	 * copy, with how to pass it on; on a phone with the system's share sheet. */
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
		if (f7.device.desktop) {
			offerToCopy({
				title: m.tool_share_title({ name: tool.name }),
				explanation: m.tool_share_explanation(),
				copyable: link,
				scannable: true,
			});
			return;
		}
		if (navigator.share) {
			await navigator.share({ title: tool.name, url: link }).catch(() => {});
			return;
		}
		try {
			await navigator.clipboard.writeText(link);
			f7.toast.show({ text: m.tool_share_copied(), closeTimeout: 2000 });
		} catch {
			// No clipboard: the person copies the link themselves.
			f7.dialog.alert(escapeHtml(link), escapeHtml(tool.name));
		}
	}

	/** A tool is made here, by talking, or by an AI agent elsewhere. */
	function offerToMakeATool() {
		f7.dialog
			.create({
				title: m.launcher_make(),
				verticalButtons: true,
				buttons: [
					{
						text: m.launcher_create_talk(),
						strong: true,
						onClick: createByTalking,
					},
					{ text: m.launcher_create_agent(), onClick: explainMakingATool },
					{ text: m.cancel() },
				],
			})
			.open();
	}

	/** An AI agent elsewhere follows the guide on the website; the link it
	 * ends with opens here on its own. */
	function explainMakingATool() {
		offerToCopy({
			title: m.launcher_make(),
			explanation: m.make_tool_explanation(),
			copyable: m.make_tool_prompt(),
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
	<Navbar title={m.launcher_title()} transparent>
		<NavRight>
			<Link
				iconOnly
				onclick={offerToMakeATool}
				data-testid="launcher-make"
				aria-label={m.launcher_make()}
			>
				<MdiIcon path={mdiPlus} size={28} />
			</Link>
		</NavRight>
	</Navbar>

	{#if $tools.length === 0}
		<div class="empty" data-testid="launcher-empty">
			<div class="empty-icon">
				<MdiIcon path={mdiViewGridPlusOutline} size={72} />
			</div>
			<h2>{m.launcher_empty_title()}</h2>
			<p>{m.launcher_empty_hint()}</p>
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

	<Popover class="tool-menu">
		<List>
			{#if statusOfTheMenu?.updateRefused}
				<li class="tool-menu-note" data-testid="tool-menu-update-refused">
					{m.tool_update_refused()}
				</li>
			{/if}
			{#if statusOfTheMenu?.localEdit}
				<li class="tool-menu-note" data-testid="tool-menu-local-edit">
					{m.tool_local_edit()}
				</li>
			{/if}
			<!-- framework7-svelte's ListButton calls its onclick twice per tap. -->
			<li>
				<a
					class="list-button item-link popover-close"
					href="#share"
					data-testid="tool-menu-share"
					onclick={() => toolOfTheMenu && share(toolOfTheMenu)}
				>
					{m.tool_share()}
				</a>
			</li>
			<li>
				<a
					class="list-button item-link popover-close"
					href="#edit"
					data-testid="tool-menu-edit"
					onclick={() => toolOfTheMenu && openEditor(toolOfTheMenu)}
				>
					{m.tool_edit()}
				</a>
			</li>
			<li>
				<a
					class="list-button item-link popover-close"
					href="#edit-file"
					data-testid="tool-menu-edit-file"
					onclick={() =>
						toolOfTheMenu && editFromFile(toolOfTheMenu, statusOfTheMenu)}
				>
					{m.tool_edit_file()}
				</a>
			</li>
			<li>
				<a
					class="list-button item-link popover-close"
					href="#clone"
					data-testid="tool-menu-clone"
					onclick={() => toolOfTheMenu && cloneTool(toolOfTheMenu)}
				>
					{m.tool_clone()}
				</a>
			</li>
			{#if statusOfTheMenu?.author && statusOfTheMenu.openChangeRequests > 0}
				<li>
					<a
						class="list-button item-link popover-close"
						href="#change-requests"
						data-testid="tool-menu-change-requests"
						onclick={() => toolOfTheMenu && offerChangeRequests(toolOfTheMenu)}
					>
						{m.tool_change_requests({
							count: statusOfTheMenu.openChangeRequests,
						})}
					</a>
				</li>
			{/if}
			<li>
				<a
					class="list-button item-link popover-close text-color-red"
					href="#delete"
					data-testid="tool-menu-delete"
					onclick={() => toolOfTheMenu && confirmDelete(toolOfTheMenu)}
				>
					{m.tool_delete()}
				</a>
			</li>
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
		padding-inline: 32px;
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

	.empty h2 {
		margin-block: 24px 8px;
		font-size: 22px;
	}

	.empty p {
		margin: 0;
		max-width: 28ch;
		opacity: 0.6;
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
		gap: 20px 12px;
		padding: 20px 16px;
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

	.tool-menu-note {
		padding: 12px 16px 4px;
		font-size: 12px;
		opacity: 0.6;
	}

	.tile span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
