export function query({ from, to }, ctx) {
	// One that failed has no output.
	return ctx.queryTools('events', { from, to }).flatMap(({ tool, output }) => (output?.events ?? []).map(event => ({ ...event, from: tool.name })));
}
