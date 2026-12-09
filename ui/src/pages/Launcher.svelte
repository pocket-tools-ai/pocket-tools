<script lang="ts">
	import { mdiPlus } from '@mdi/js';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { Fab, Navbar, Page, f7 } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import type {
		ChangeRequest,
		EditOutcome,
		Tool,
		ToolStatus,
	} from '../lib/backend';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
	import { backend } from '../lib/backend';
	import { m } from '../lib/paraglide/messages.js';
	import { tapHold } from '../lib/tap-hold';
	import { useSignal } from '../lib/use-signal';

	let { f7router }: { f7router: { navigate: (url: string) => void } } =
		$props();

	const tools = useSignal(() => backend.tools.value);

	async function offerToolActions(tool: Tool) {
		const status = await backend.toolStatus(tool.id).catch(() => undefined);
		const buttons: {
			text: string;
			label?: boolean;
			color?: string;
			onClick?: () => void;
		}[] = [{ text: escapeHtml(tool.name), label: true }];
		if (status?.untrusted)
			buttons.push({ text: m.tool_untrusted(), label: true });
		buttons.push(
			{ text: m.tool_share(), onClick: () => share(tool) },
			{ text: m.tool_edit(), onClick: () => edit(tool, status) },
			{ text: m.tool_clone(), onClick: () => cloneTool(tool) },
		);
		if (status?.owner && status.openChangeRequests > 0)
			buttons.push({
				text: m.tool_change_requests({ count: status.openChangeRequests }),
				onClick: () => offerChangeRequests(tool),
			});
		buttons.push({
			text: m.tool_delete(),
			color: 'red',
			onClick: () => confirmDelete(tool),
		});
		f7.actions.create({ buttons: [buttons, [{ text: m.cancel() }]] }).open();
	}

	/** An edited zip of the tool, as a coding agent hands it over. */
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

	/** Applies an edited zip: the owner publishes it; anyone else suggests it
	 * to the owner. */
	async function edit(tool: Tool, status: ToolStatus | undefined) {
		const zip = await pickToolFile();
		if (!zip) return;
		let summary = '';
		if (!status?.owner) {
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

	async function offerChangeRequests(tool: Tool) {
		const requests = await backend.changeRequests(tool.id);
		f7.actions
			.create({
				buttons: [
					[
						{ text: escapeHtml(tool.name), label: true },
						...requests.map(request => ({
							text: escapeHtml(request.summary),
							onClick: () => confirmAccept(tool, request),
						})),
					],
					[{ text: m.cancel() }],
				],
			})
			.open();
	}

	function confirmAccept(tool: Tool, request: ChangeRequest) {
		const summary = escapeHtml(request.summary);
		const accept = request.changesRules
			? m.tool_change_request_accept_rules({ summary })
			: m.tool_change_request_accept({ summary });
		const question = request.outdated
			? `${accept}<br><br>${m.tool_change_request_outdated()}`
			: accept;
		f7.dialog.confirm(question, escapeHtml(tool.name), async () => {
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
		});
	}

	/** Hands the tool to the mailbox, then offers its link with the system's
	 * share sheet, or copies it where there is none. */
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

	/** The link in the tool's QR code: scanned on a phone, pasted elsewhere. */
	async function readLink(): Promise<string | undefined> {
		if (/Android|iPhone|iPad/.test(navigator.userAgent)) {
			const { Format, scan } =
				await import('@tauri-apps/plugin-barcode-scanner');
			const scanned = await scan({ formats: [Format.QRCode] });
			return scanned.content;
		}
		// Handed over once the dialog has closed: Framework7 queues dialogs, so
		// one the install opens would otherwise wait behind this one for good.
		return new Promise(resolve => {
			let link: string | undefined;
			f7.dialog
				.prompt(m.add_tool_paste(), m.launcher_add(), pasted => {
					link = pasted;
				})
				.once('closed', () => resolve(link));
		});
	}

	// framework7-svelte's Fab calls its onclick twice per tap.
	let adding = false;

	async function addTool() {
		if (adding) return;
		adding = true;
		try {
			const link = await readLink();
			if (link?.trim()) await installFrom(link);
		} finally {
			adding = false;
		}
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
				{#if tool.iconUrl}<img src={tool.iconUrl} alt="" />{/if}
				<span>{tool.name}</span>
			</button>
		{/each}
	</div>

	{#if dropping}
		<div class="drop" data-testid="launcher-drop">{m.launcher_drop()}</div>
	{/if}

	<Fab
		position="center-bottom"
		onclick={addTool}
		data-testid="launcher-add"
		aria-label={m.launcher_add()}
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

	.tile span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
