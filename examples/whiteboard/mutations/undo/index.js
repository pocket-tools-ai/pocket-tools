export function mutate({ board }, ctx) {
	const action = ctx.query('board', { board }).board?.myActions.at(-1);
	if (action) ctx.createOperation(ctx.topic('boards'), 'undo', { action });
}
