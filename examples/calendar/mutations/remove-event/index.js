export function mutate({ event }, ctx) {
	ctx.createOperation(ctx.topic('events'), 'remove-event', { event });
}
