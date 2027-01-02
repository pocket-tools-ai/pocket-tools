// The columns every board starts with, and those added to it.
const isColumn = (column, ctx) => ['todo', 'doing', 'done'].includes(column) || ctx.get(column).type === 'add-column';

const isChangeOf = (card, { type, payload }) => (type === 'edit-card' || type === 'move-card') && payload.card === card;

export function validate(op, ctx) {
	const { card, column, after } = op.payload;
	if (ctx.get(card).type !== 'add-card' || !isColumn(column, ctx)) return false;
	return after === undefined || isChangeOf(card, ctx.get(after));
}
