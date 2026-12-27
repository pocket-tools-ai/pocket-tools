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

export function messageOf(error: unknown): string {
	if (isCommandError(error) || error instanceof Error) return error.message;
	return String(error);
}
