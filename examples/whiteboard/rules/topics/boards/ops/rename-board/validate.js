export function validate(op, ctx) {
	const { board, name, after } = op.payload;
	if (ctx.get(board).type !== 'add-board' || name.trim().length === 0) return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'rename-board' && earlier.payload.board === board;
}
