export function validate(op, ctx) {
	const { board, strokes } = op.payload;
	return strokes.every(hash => {
		const stroke = ctx.get(hash);
		return stroke.type === 'add-stroke' && stroke.payload.board === board;
	});
}
