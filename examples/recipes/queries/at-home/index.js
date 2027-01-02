export function query(_input, ctx) {
	// One that failed has no output.
	const answers = ctx.queryTools('stock', {}).filter(({ output }) => output);
	return { items: answers.flatMap(({ output }) => output.items), tools: answers.map(({ tool }) => tool.name) };
}
