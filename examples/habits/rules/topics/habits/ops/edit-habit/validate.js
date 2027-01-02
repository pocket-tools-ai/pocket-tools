function isChangeOf(habit, { type, payload }) {
	return ['edit-habit', 'plan-weekday', 'mark-day'].includes(type) && payload.habit === habit;
}

export function validate(op, ctx) {
	const { habit, name, after } = op.payload;
	if (name !== undefined && name.trim().length === 0) return false;
	if (ctx.get(habit).type !== 'add-habit') return false;
	return after === undefined || isChangeOf(habit, ctx.get(after));
}
