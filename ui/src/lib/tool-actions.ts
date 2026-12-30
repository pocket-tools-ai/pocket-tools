import { save } from '@tauri-apps/plugin-dialog';
import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { alertOnFailure, doneOrAlert, toast, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { getLocale } from './paraglide/runtime.js';
import { mutate, queryClient } from './queries/client';
import { type Tool, toolQueries } from './queries/tools';
import { showShareDialog } from './share-dialog';
import { openFileShareSheet, openShareSheet } from './share-sheet';
import { showEditor } from './show-editor';

export async function editTool(tool: Tool) {
	const opened = await alertOnFailure(m.editor_open_failed(), () =>
		commands.openEditor(tool.id),
	);
	if (opened) showEditor(opened);
}

export function showInvite(tool: Tool) {
	f7.views.main.router.navigate(`/tool/${tool.id}/invite/`);
}

/** One thing in the tool, which the tool itself offers to share: on a phone
 * straight to the system's share sheet, since the tool's own button already
 * said what is shared. */
export async function shareInTool(
	tool: Tool,
	route: string | null,
	title: string | null,
) {
	const link = await withPreloader(
		m.tool_sharing(),
		m.tool_share_failed(),
		async () => {
			const link = await commands.inviteLink(tool.id, route, getLocale());
			if (link === null) throw new Error(m.tool_invite_none());
			return link;
		},
	);
	if (!link) return;
	// Android's WebView has no `navigator.share`: the app opens the sheet. It
	// takes only text: the title goes with the link, as a message.
	if (!f7.device.desktop)
		return openShareSheet(title ? `${title}\n${link}` : link);
	showShareDialog({
		title: title ?? m.tool_share_title({ name: tool.name }),
		explanation: m.tool_share_item_explanation(),
		link,
	});
}

/** A computer saves it where the person says; a phone hands it to whichever app
 * they choose. */
export async function exportTool(tool: Tool) {
	if (!f7.device.desktop) {
		await alertOnFailure(m.tool_save_failed(), async () =>
			openFileShareSheet(await commands.toolFileToShare(tool.id), tool.name),
		);
		return;
	}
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

export function cloneTool(tool: Tool, cloned?: () => void) {
	f7.dialog.prompt(
		m.tool_clone_name(),
		m.tool_clone(),
		async name => {
			if (!name.trim()) return;
			const cloneId = await withPreloader(
				m.tool_cloning(),
				m.tool_clone_failed(),
				() => mutate(commands.cloneTool(tool.id, name)),
			);
			if (!cloneId) return;
			toast(m.tool_cloned());
			cloned?.();
		},
		undefined,
		escapeHtml(m.tool_clone_default({ name: tool.name })),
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
			const isDeleted = await doneOrAlert(m.tool_delete_failed(), () =>
				mutate(commands.deleteTool(tool.id)),
			);
			if (isDeleted) deleted?.();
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
