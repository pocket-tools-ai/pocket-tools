// The columns every board starts with, and those added to it.
const isColumn = (column, ctx) => ['todo', 'doing', 'done'].includes(column) || ctx.get(column).type === 'add-column';

export function validate(op, ctx) {
	const { column, name, after } = op.payload;
	if (name.trim().length === 0 || !isColumn(column, ctx)) return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'edit-column' && earlier.payload.column === column;
}
