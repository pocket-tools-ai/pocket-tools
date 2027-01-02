export function validate(op, ctx) {
	return ctx.get(op.payload.recipe).type === 'add-recipe';
}
