export function validate(op, ctx) {
	const item = ctx.get(op.payload.item);
	return (
		item !== null &&
		item.type === 'add-item' &&
		item.author === op.author &&
		op.payload.text.trim().length > 0
	);
}
