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
 * served of either is the page's files, by their paths in it. */
export function toolFileUrl(folder: string, path: string) {
	// convertFileSrc would encode the slashes of a path, so it only gives
	// the platform's way of writing the scheme's root.
	return `${toolsRoot()}${folder}/${path}`;
}

/** The icon a tool's manifest names, which its page can't load. */
export function toolIconUrl(toolId: string, icon: string) {
	return toolFileUrl(`${toolId}.icon`, icon);
}

function toolsRoot() {
	// End-to-end builds serve tools from the app's own origin, only because
	// WebKitGTK's driver can't enter a frame of another origin.
	if (import.meta.env.E2E_BUILD) {
		return `${convertFileSrc('', 'tauri')}__tools/`;
	}
	return convertFileSrc('', 'tool');
}
