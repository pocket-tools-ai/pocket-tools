// The first one starts the person's own topic.
export function mutate({ name, weekdays = [1, 2, 3, 4, 5, 6, 7] }, ctx) {
	const topic = ctx.query('my-topics')[0] ?? ctx.createSpace('habits');
	ctx.createOperation(topic, 'add-habit', { name: name.trim(), weekdays });
	return { added: 1 };
}
