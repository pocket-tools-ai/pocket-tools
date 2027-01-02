export function mutate({ other, after, to }, ctx) {
	ctx.createOperation(ctx.query('matches-with', { other }).topic, 'point', { after, to });
}
