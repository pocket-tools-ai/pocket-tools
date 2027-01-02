export function mutate({ album, photo }, ctx) {
	ctx.createOperation(album, 'remove-photo', { photo });
}
