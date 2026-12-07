<script lang="ts">
	import { mdiPlus } from '@mdi/js';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { Fab, Navbar, Page, f7 } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import type { InstalledTool } from '../lib/backend';
	import { escapeHtml } from '../lib/html';
	import { installFrom } from '../lib/links';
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
						{ text: m.tool_share(), onClick: () => share(tool) },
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

	/** Hands the tool to the mailbox, then offers its link with the system's
	 * share sheet, or copies it where there is none. */
	async function share(tool: InstalledTool) {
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

	function confirmDelete(tool: InstalledTool) {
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
				<img src={backend.toolUrl(tool.id, 'icon.svg')} alt="" />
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
