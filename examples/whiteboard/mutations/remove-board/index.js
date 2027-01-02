export function mutate({ board }, ctx) {
	ctx.createOperation(ctx.topic('boards'), 'remove-board', { board });
}
