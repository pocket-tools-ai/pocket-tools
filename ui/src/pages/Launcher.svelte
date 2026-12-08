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
	import type { Tool } from '../lib/backend';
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

	function offerToolActions(tool: Tool, tile: EventTarget | null) {
		toolOfTheMenu = tool;
		f7.popover.open('.tool-menu', tile as HTMLElement);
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

	/** Tools are made by an AI agent that follows the guide on the website;
	 * the link it ends with opens here on its own. */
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
				onclick={explainMakingATool}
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

	.tile span {
		max-width: 84px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
