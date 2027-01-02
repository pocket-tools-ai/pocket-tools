export function mutate({ other }, ctx) {
	ctx.createOperation(ctx.query('matches-with', { other }).topic, 'ask', {});
}
