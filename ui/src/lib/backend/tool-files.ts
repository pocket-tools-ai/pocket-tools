import { convertFileSrc } from '@tauri-apps/api/core';

const TOOL_SCHEME = 'tool';

/** `folder` is a tool's id, or an editor's draft or render. */
export function toolFileUrl(folder: string, path: string) {
	// convertFileSrc would encode the slashes of a path, so it only gives
	// the platform's way of writing the scheme's root.
	return `${convertFileSrc('', TOOL_SCHEME)}${folder}/${path}`;
}
