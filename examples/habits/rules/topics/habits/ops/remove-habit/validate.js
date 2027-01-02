export function validate(op, ctx) {
	return ctx.get(op.payload.habit).type === 'add-habit';
}
