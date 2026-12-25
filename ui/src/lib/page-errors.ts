// What went wrong in a tool's page, as `toolkit/error-reporter.js` tells it,
// and what the coding agent is asked to fix it.

export interface PageError {
	kind: 'uncaught' | 'unhandledRejection' | 'consoleError' | 'fileNotLoaded';
	message: string;
	/** With the tool's files as `ui/…`, so the coding agent finds them. */
	stack: string;
}

const KINDS: PageError['kind'][] = [
	'uncaught',
	'unhandledRejection',
	'consoleError',
	'fileNotLoaded',
];

// The page is the tool's: what it sends is checked, not trusted.
export function pageErrorOf(sent: unknown): PageError | undefined {
	if (typeof sent !== 'object' || sent === null) return undefined;
	const { kind, message, stack } = sent as Record<string, unknown>;
	if (!KINDS.includes(kind as PageError['kind'])) return undefined;
	if (typeof message !== 'string' || typeof stack !== 'string')
		return undefined;
	return { kind: kind as PageError['kind'], message, stack };
}

const HOW_IT_FAILED: Record<PageError['kind'], string> = {
	uncaught: 'An uncaught error',
	unhandledRejection: 'A promise rejected with nothing to catch it',
	consoleError: 'An error logged with console.error',
	fileNotLoaded: 'A file that could not load',
};

// The same error twice says nothing more.
const MAX_SHOWN = 5;

/** What the coding agent is asked, with each error as the page told it,
 * the first one first: what follows often comes of it. */
export function fixRequest(errors: PageError[]): string {
	const seen = new Set<string>();
	const distinct = errors.filter(error => {
		const key = `${error.kind}\n${error.message}`;
		if (seen.has(key)) return false;
		seen.add(key);
		return true;
	});
	const told = distinct.slice(0, MAX_SHOWN).map(error => {
		const stack = error.stack.trim() ? `\n${error.stack.trim()}` : '';
		return `${HOW_IT_FAILED[error.kind]}:\n${error.message}${stack}`;
	});
	return [
		'The tool failed while the person was using it. Find out why from what its page said, and fix it, changing nothing else. It may be written for an older version of the app, which had other names or places for things: follow the instructions as they are now.',
		...told,
	].join('\n\n');
}
