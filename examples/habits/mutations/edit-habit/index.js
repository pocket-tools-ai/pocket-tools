// It names the change it follows, and so stays after it whatever the clocks say.
export function mutate({ habit, ...change }, ctx) {
	const { topic, lastChange } = ctx.query('all-habits').find(({ hash }) => hash === habit);
	ctx.createOperation(topic, 'edit-habit', { habit, ...change, ...(lastChange && { after: lastChange }) });
}
