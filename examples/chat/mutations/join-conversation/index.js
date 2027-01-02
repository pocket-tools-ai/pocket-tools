export function mutate({ conversation }, ctx) {
	ctx.joinSpace('conversations', conversation);
}
