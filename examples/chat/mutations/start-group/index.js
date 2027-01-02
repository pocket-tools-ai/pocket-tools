export function mutate({ conversation, name, picture }, ctx) {
	const blobs = picture ? [ctx.storeBlob(picture, { topic: conversation })] : [];
	ctx.createOperation(conversation, 'start-group', name ? { name } : {}, { blobs });
}
