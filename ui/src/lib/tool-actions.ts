import { save } from '@tauri-apps/plugin-dialog';
import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { alertFailure, alertOnFailure, toast, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { type Tool, toolQueries } from './queries/tools';
import { showShareDialog } from './share-dialog';
import { openShareSheet } from './share-sheet';
import { showEditor } from './show-editor';
import { lastRoute } from './tool-routes';

/** A customization another of the person's devices left behind is brought
 * along first, so the draft begins from it. */
export async function editTool(tool: Tool) {
	await mutate(commands.bringCustomizationAlong(tool.id)).catch(error => {
		console.warn(
			`Could not bring the customization of ${tool.id} along`,
			error,
		);
	});
	const opened = await alertOnFailure(m.editor_open_failed(), () =>
		commands.openEditor(tool.id),
	);
	if (opened) showEditor(opened);
}

/** Android's WebView has no `navigator.share`: the app opens the sheet. */
export async function shareTool(tool: Tool) {
	const link = await withPreloader(
		m.tool_sharing(),
		m.tool_share_failed(),
		() => commands.shareTool(tool.id, lastRoute(tool.id)),
	);
	if (!link) return;
	showShareDialog({
		title: m.tool_share_title({ name: tool.name }),
		explanation: m.tool_share_explanation(),
		link,
		openShareSheet: () => {
			openShareSheet(link).catch(error =>
				alertFailure(m.tool_share_failed(), error),
			);
		},
	});
}

export async function exportTool(tool: Tool) {
	const path = await save({
		defaultPath: `${tool.name}.tool`,
		filters: [{ name: m.tool_file_kind(), extensions: ['tool'] }],
	});
	if (!path) return;
	await alertOnFailure(m.tool_save_failed(), async () => {
		await commands.saveToolFile(tool.id, path);
		toast(m.tool_saved_file());
	});
}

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

/** Asks first: the person's changes are gone then. */
export function removeCustomization(tool: Tool) {
	f7.dialog.confirm(
		m.tool_customization_remove_confirm(),
		escapeHtml(tool.name),
		async () => {
			await alertOnFailure(m.tool_customization_remove_failed(), async () => {
				await mutate(commands.removeCustomization(tool.id));
				toast(m.tool_customization_removed());
			});
		},
	);
}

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

/** All of it is read first, so the page shows whole from the start. */
export async function showToolManagement(tool: Tool) {
	await Promise.all([
		queryClient.query(toolQueries.tool(tool.id)),
		queryClient.query(toolQueries.changeRequestsToAnswer(tool.id)),
		queryClient.query(toolQueries.myChangeRequests(tool.id)),
	]).catch(error => console.error(`Could not read about ${tool.id}`, error));
	f7.views.main.router.navigate(`/tool/${tool.id}/manage/`);
}
