export function mutate({ album }, ctx) {
	ctx.joinSpace('albums', album);
}
