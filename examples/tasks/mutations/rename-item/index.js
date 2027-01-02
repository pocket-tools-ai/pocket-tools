// It names the change it follows, and so stays after it whatever the clocks say.
export function mutate({ item, text }, ctx) {
	const after = ctx.query('items').find(({ hash }) => hash === item)?.lastEdit;
	ctx.createOperation(ctx.topic('items'), 'edit-item', { item, text, ...(after && { after }) });
}
