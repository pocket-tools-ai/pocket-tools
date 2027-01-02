// An edit says only what it changes, `null` for a time taken away, so two
// people changing different things of an event both keep what they did.
export function query(_input, ctx) {
	const events = new Map();
	for (const { hash, type, payload } of ctx.operationsInOrder(ctx.topic('events'))) {
		const { event, ...changes } = payload;
		if (type === 'add-event') events.set(hash, { ...payload, hash });
		if (type === 'edit-event' && events.has(event)) events.set(event, { ...events.get(event), ...changes });
		if (type === 'remove-event') events.delete(event);
	}
	return [...events.values()];
}
