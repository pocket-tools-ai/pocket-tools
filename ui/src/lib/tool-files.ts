import { convertFileSrc } from '@tauri-apps/api/core';

// As crates/tool/src/bundle/layout.rs has it.
const PAGE = 'ui/';

export const uiPath = (path: string) => `${PAGE}${path}`;

export function shownPath(path: string) {
	for (const folder of [PAGE, 'rules/'])
		if (path.startsWith(folder)) return path.slice(folder.length);
	return path;
}

/** `folder` is a tool's id, or an editor's draft or render. Each has an address
 * of its own, as src-tauri/src/tool_folder_addresses.rs gives it. */
export function toolFileUrl(folder: string, path: string) {
	// A label of a host holds 63 characters, and a tool's id is 64.
	const labels = folder.replace(/^([0-9a-f]{32})(?=[0-9a-f]{32})/, '$1.');
	return `${folderUrl(labels)}${path}`;
}

/** At its own address: it is not among the page's files. */
export function toolIconUrl(
	toolId: string,
	icon: string,
	runningBundle: string,
) {
	return toolFileUrl(
		`${toolId}.icon`,
		withVersionToFetchAnew(icon, runningBundle),
	);
}

export function draftIconUrl(editorId: string, version: string) {
	return toolFileUrl(
		`${editorId}.draft-icon`,
		withVersionToFetchAnew('icon', version),
	);
}

/** An image is not loaded again while its address stays the same. */
function withVersionToFetchAnew(path: string, version: string) {
	return `${path}?v=${version}`;
}

function folderUrl(labels: string) {
	// WebKitGTK's driver can't enter a frame of another origin.
	if (import.meta.env.E2E_BUILD) {
		return `${convertFileSrc('', 'tauri')}__tools/${labels}/`;
	}
	// convertFileSrc knows how the platform writes a scheme's address.
	return convertFileSrc('', 'tool').replace('localhost', `${labels}.localhost`);
}
