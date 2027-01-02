export function mutate({ poll }, ctx) {
	ctx.createOperation(ctx.topic('polls'), 'remove-poll', { poll });
}
