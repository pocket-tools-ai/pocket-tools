export function mutate(changes, ctx) {
	ctx.createOperation(ctx.topic('events'), 'edit-event', changes);
}
