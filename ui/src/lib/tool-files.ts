import { convertFileSrc } from '@tauri-apps/api/core';

// Where a tool's page is among its files, as crates/tool/src/bundle/layout.rs
// has it.
const PAGE = 'ui/';

/** The path among the tool's files of one of its page's. */
export const uiPath = (path: string) => `${PAGE}${path}`;

/** A tool's file as people are shown it, without the folders every tool
 * has. */
export function shownPath(path: string) {
	for (const folder of [PAGE, 'rules/'])
		if (path.startsWith(folder)) return path.slice(folder.length);
	return path;
}

/** `folder` is a tool's id, or an editor's draft or render: what is
 * served of either is the page's files, by their paths in it. Each has an
 * address of its own, as src-tauri/src/tool_folder_addresses.rs gives it. */
export function toolFileUrl(folder: string, path: string) {
	// A label of a host holds 63 characters, and a tool's id is 64.
	const labels = folder.replace(/^([0-9a-f]{32})(?=[0-9a-f]{32})/, '$1.');
	return `${folderUrl(labels)}${path}`;
}

/** The icon a tool's manifest names, which its page can't load. */
export function toolIconUrl(toolId: string, icon: string) {
	return toolFileUrl(`${toolId}.icon`, icon);
}

function folderUrl(labels: string) {
	// End-to-end builds serve tools from the app's own origin, only because
	// WebKitGTK's driver can't enter a frame of another origin.
	if (import.meta.env.E2E_BUILD) {
		return `${convertFileSrc('', 'tauri')}__tools/${labels}/`;
	}
	// convertFileSrc knows how the platform writes a scheme's address.
	return convertFileSrc('', 'tool').replace('localhost', `${labels}.localhost`);
}
