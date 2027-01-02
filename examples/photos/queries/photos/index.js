export function query({ from, to, limit }, ctx) {
	const photos = ctx
		.query('all-albums')
		.flatMap(({ name, photos }) => photos.map(photo => ({ ...photo, album: name, day: photo.taken.slice(0, 10) })))
		.filter(({ day }) => day >= from && day <= to)
		.sort((a, b) => (a.taken < b.taken) - (a.taken > b.taken));
	const given = [];
	for (const { hash, day, album, thumbnail } of photos) {
		if (given.length === limit) break;
		const image = imageOf(thumbnail, ctx);
		if (image) given.push({ id: hash, day, album, image });
	}
	return { photos: given };
}

function imageOf(blob, ctx) {
	try {
		return ctx.readBlob(blob);
	} catch {
		// It has not reached this device yet.
		return null;
	}
}
