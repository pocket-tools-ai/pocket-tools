export function validate(op, ctx) {
	const { name, replaces, after } = op.payload;
	const changesOneThing = name === undefined ? op.blobs.length === 1 : name.trim().length > 0 && op.blobs.length === 0;
	return (
		changesOneThing &&
		(replaces === undefined || ['start-group', 'edit-group'].includes(ctx.get(replaces).type)) &&
		(after === undefined || ctx.get(after).type !== 'delete-message')
	);
}
