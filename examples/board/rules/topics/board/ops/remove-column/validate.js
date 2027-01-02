// The columns every board starts with, and those added to it.
const isColumn = (column, ctx) => ['todo', 'doing', 'done'].includes(column) || ctx.get(column).type === 'add-column';

export function validate(op, ctx) {
	const { column, cardsTo } = op.payload;
	return column !== cardsTo && isColumn(column, ctx) && isColumn(cardsTo, ctx);
}
