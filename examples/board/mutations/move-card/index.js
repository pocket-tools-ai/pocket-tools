// It names the change it follows, and so stays after it whatever the clocks say.
export function mutate({ card, ...place }, ctx) {
	const after = ctx.query('columns').flatMap(({ cards }) => cards).find(({ hash }) => hash === card)?.lastChange;
	ctx.createOperation(ctx.topic('board'), 'move-card', { card, ...(after && { after }), ...place });
}
