// It names the naming it follows, and so stays after it whatever the clocks say.
export function mutate({ board, name }, ctx) {
	const after = ctx.query('board', { board }).board?.lastRename;
	ctx.createOperation(ctx.topic('boards'), 'rename-board', { board, name, ...(after && { after }) });
}
