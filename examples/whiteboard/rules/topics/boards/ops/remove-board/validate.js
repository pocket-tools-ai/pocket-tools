export function validate(op, ctx) {
	const board = ctx.get(op.payload.board);
	return board.type === 'add-board' && board.author === op.author;
}
