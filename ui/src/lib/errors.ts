import type { CommandError } from './bindings';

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
	if (isCommandError(error) || error instanceof Error) return error.message;
	return String(error);
}

/** Rejects as `command` does, with only the message: for whoever tells
 * failures apart by what they say. */
export function byMessage<T>(command: Promise<T>): Promise<T> {
	return command.catch((error: unknown) => {
		throw messageOf(error);
	});
}
