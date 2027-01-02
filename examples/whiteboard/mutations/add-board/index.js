export function mutate(_input, ctx) {
	return ctx.createOperation(ctx.topic('boards'), 'add-board', {}).hash;
}
