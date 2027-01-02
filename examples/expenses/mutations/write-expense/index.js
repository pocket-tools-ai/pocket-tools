export function mutate(expense, ctx) {
	ctx.createOperation(ctx.topic('expenses'), 'add-expense', expense);
}
