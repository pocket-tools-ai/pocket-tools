// It names the change it follows, and so stays after it whatever the clocks say.
export function mutate({ item, by }, ctx) {
	const after = ctx.query('items').find(({ hash }) => hash === item)?.lastChange;
	ctx.createOperation(ctx.topic('items'), 'change-quantity', { item, by, ...(after && { after }) });
}
