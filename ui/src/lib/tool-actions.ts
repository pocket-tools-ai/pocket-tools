import { f7 } from 'framework7-svelte';

import { commands } from './bindings';
import { doneOrAlert, toast, withPreloader } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { getLocale } from './paraglide/runtime.js';
import { mutate, queryClient } from './queries/client';
import { type Tool, toolQueries } from './queries/tools';
import { showShareDialog } from './share-dialog';
import { openShareSheet } from './share-sheet';
import { openEditor, openMerge } from './show-editor';

export const editTool = (tool: Tool) => openEditor(tool.id);

export const mergeVersions = (tool: Tool) => openMerge(tool.id);

export function showAuthors(tool: Tool) {
	f7.views.main.router.navigate(`/tool/${tool.id}/authors/`);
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
export async function showToolPermissions(tool: Tool) {
	await Promise.all([
		queryClient.query(toolQueries.tool(tool.id)),
		queryClient.query(toolQueries.bridgedCallPermissions(tool.id)),
	]).catch(error => console.error(`Could not read about ${tool.id}`, error));
	f7.views.main.router.navigate(`/tool/${tool.id}/permissions/`);
}
