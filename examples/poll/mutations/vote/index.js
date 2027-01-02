export function mutate(vote, ctx) {
	ctx.createOperation(ctx.topic('polls'), 'vote', vote);
}
