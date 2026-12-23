// What can be done with a tool on this device, from its menu on the
// launcher and from its info page alike.
import { save } from '@tauri-apps/plugin-dialog';
import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { offerToCopy } from './copyable-dialog';
import { orTellWhy, toast, withPreloader } from './dialogs';
import { messageOf } from './errors';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { type Tool, toolQueries } from './queries/tools';
import { openShareSheet } from './share-sheet';
import { showEditor } from './show-editor';
import { lastRoute } from './tool-routes';

/** Opens the tool in the tool editor, to change it by talking. What anyone
 * but its author changes there is their own, or suggested to the author. */
export async function editTool(tool: Tool) {
	const opened = await orTellWhy(m.editor_open_failed(), () =>
		commands.openEditor(tool.id),
	);
	if (opened) showEditor(opened);
}

/** Hands the tool to the relay, then offers its link, which opens where the
 * person last was in it, to copy or to scan,
 * with how to pass it on, and on a phone to hand to the system's share
 * sheet: Android's WebView has no `navigator.share`. */
export async function shareTool(tool: Tool) {
	const link = await withPreloader(
		m.tool_sharing(),
		m.tool_share_failed(),
		() => commands.shareTool(tool.id, lastRoute(tool.id)),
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
									escapeHtml(messageOf(error)),
									m.tool_share_failed(),
								),
							);
						},
					},
				]
			: [],
	});
}

/** Saves the tool as a `.tool` file, which another computer opens with the
 * app; nothing is uploaded. Only desktops have files to save to. */
export async function exportTool(tool: Tool) {
	const path = await save({
		defaultPath: `${tool.name}.tool`,
		filters: [{ name: m.tool_file_kind(), extensions: ['tool'] }],
	});
	if (!path) return;
	await orTellWhy(m.tool_save_failed(), async () => {
		await commands.saveToolFile(tool.id, path);
		toast(m.tool_saved_file());
	});
}

/** A new tool of this device's from this one, under a name of its own. */
export function cloneTool(tool: Tool) {
	f7.dialog.prompt(
		m.tool_clone_name(),
		m.tool_clone(),
		async name => {
			if (!name.trim()) return;
			await withPreloader(m.tool_cloning(), m.tool_clone_failed(), async () => {
				await mutate(commands.cloneTool(tool.id, name));
				toast(m.tool_cloned());
			});
		},
		undefined,
		m.tool_clone_default({ name: tool.name }),
	);
}

/** Asks first: what the person made theirs of the tool is gone then. */
export function backToOfficial(tool: Tool) {
	f7.dialog.confirm(
		m.tool_own_back_confirm(),
		escapeHtml(tool.name),
		async () => {
			await orTellWhy(m.tool_own_back_failed(), async () => {
				await mutate(commands.useOfficial(tool.id));
				toast(m.tool_own_back_done());
			});
		},
	);
}

/** Asks first; `deleted` runs once it is gone. */
export function deleteTool(tool: Tool, deleted?: () => void) {
	f7.dialog.confirm(
		m.tool_delete_confirm({ name: escapeHtml(tool.name) }),
		m.tool_delete(),
		async () => {
			await mutate(commands.deleteTool(tool.id));
			deleted?.();
		},
	);
}

/** The page with everything about the tool and what can be done with it,
 * once that is known: it shows whole from the start. */
export async function showToolManagement(tool: Tool) {
	await Promise.all([
		queryClient.query(toolQueries.about(tool.id)),
		queryClient.query(toolQueries.changeRequests(tool.id)),
	]).catch(error => console.error(`Could not read about ${tool.id}`, error));
	f7.views.main.router.navigate(`/tool/${tool.id}/manage/`);
}
