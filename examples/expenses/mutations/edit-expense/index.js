// It names the edit it follows, and so stays after it whatever the clocks say.
export function mutate({ expense, ...changes }, ctx) {
	const after = ctx.query('ledger').entries.find(({ hash }) => hash === expense)?.lastEdit;
	ctx.createOperation(ctx.topic('expenses'), 'edit-expense', { expense, ...changes, ...(after && { after }) });
}
