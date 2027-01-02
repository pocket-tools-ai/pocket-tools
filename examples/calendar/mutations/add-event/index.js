export function mutate({ title, day, start, end }, ctx) {
	ctx.createOperation(ctx.topic('events'), 'add-event', { title: title.trim(), day, ...(start && { start }), ...(end && { end }) });
	return { added: 1 };
}
