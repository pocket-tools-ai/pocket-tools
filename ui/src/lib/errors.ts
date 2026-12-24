import type { CommandError } from './bindings';
import { m } from './paraglide/messages.js';

export function isCommandError(error: unknown): error is CommandError {
	return (
		typeof error === 'object' &&
		error !== null &&
		'kind' in error &&
		'message' in error &&
		typeof error.message === 'string'
	);
}

/** What a failure says, whether a command, the platform or a plugin failed. */
export function messageOf(error: unknown): string {
	if (isCommandError(error) && error.kind === 'toolChangedSince')
		return m.editor_tool_changed_since({ name: error.message });
	if (isCommandError(error) || error instanceof Error) return error.message;
	return String(error);
}
