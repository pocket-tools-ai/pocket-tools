export function validate(op, ctx) {
	return ctx.get(op.payload.board).type === 'add-board';
}
