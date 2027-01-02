export function mutate({ points }, ctx) {
	ctx.createOperation(ctx.topic('scores'), 'add-score', { points });
}
