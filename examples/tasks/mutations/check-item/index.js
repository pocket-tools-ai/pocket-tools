// It names the change it follows, and so stays after it whatever the clocks say.
export function mutate({ item, done }, ctx) {
	const after = ctx.query('items').find(({ hash }) => hash === item)?.lastCheck;
	ctx.createOperation(ctx.topic('items'), 'check-item', { item, done, ...(after && { after }) });
}
