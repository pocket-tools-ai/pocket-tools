export function mutate({ conversation, name, picture }, ctx) {
	const { lastEdit } = ctx.query('group-of', { conversation });
	const blobs = picture ? [ctx.storeBlob(picture, { topic: conversation })] : [];
	const edit = { ...(name && { name }), ...(lastEdit && { replaces: lastEdit }), ...afterLastOf(conversation, ctx) };
	ctx.createOperation(conversation, 'edit-group', edit, { blobs });
}

// Naming the last one seen keeps it after that, whatever the clocks say.
function afterLastOf(conversation, ctx) {
	const last = ctx.query('newest-of', { conversation, count: 30 }).shown.at(-1);
	return last ? { after: last.hash } : {};
}
