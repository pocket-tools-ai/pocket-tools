export function query(_input, ctx) {
	return { albums: ctx.query('all-albums').map(({ album, name, photos }) => ({ id: album, name, photos: photos.length })) };
}
