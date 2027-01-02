export function query({ ingredient }, ctx) {
	// One that failed has no output.
	return ctx.queryTools('recipes', { ingredient }).flatMap(({ tool, output }) => (output?.recipes ?? []).map(recipe => ({ ...recipe, from: tool.name })));
}
