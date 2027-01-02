export function mutate({ album, taken, photo, thumbnail }, ctx) {
	const blobs = [photo, thumbnail].map(file => ctx.storeBlob(file, { topic: album }));
	ctx.createOperation(album, 'add-photo', { taken }, { blobs });
}
