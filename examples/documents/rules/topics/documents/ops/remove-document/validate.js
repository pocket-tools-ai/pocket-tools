export function validate(op, ctx) {
	const document = ctx.get(op.payload.document);
	return document.type === 'add-document' && document.author === op.author;
}
