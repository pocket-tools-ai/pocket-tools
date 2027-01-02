export function query({ from, to }, ctx) {
	// One that failed has no output.
	const answers = ctx.queryTools('events', { from, to }).filter(({ output }) => output);
	return answers.length === 0 ? null : answers.flatMap(({ tool, output }) => output.events.map(event => ({ ...event, from: tool.name })));
}
