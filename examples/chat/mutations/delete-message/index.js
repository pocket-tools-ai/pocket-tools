export function mutate({ conversation, message }, ctx) {
	ctx.createOperation(conversation, 'delete-message', { message });
}
