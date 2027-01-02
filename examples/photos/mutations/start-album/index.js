export function mutate({ name }, ctx) {
	const album = ctx.createSpace('albums');
	ctx.createOperation(album, 'name-album', { name });
	return album;
}
