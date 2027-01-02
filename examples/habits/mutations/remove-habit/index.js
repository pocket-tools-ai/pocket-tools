export function mutate({ habit }, ctx) {
	const { topic } = ctx.query('all-habits').find(({ hash }) => hash === habit);
	ctx.createOperation(topic, 'remove-habit', { habit });
}
