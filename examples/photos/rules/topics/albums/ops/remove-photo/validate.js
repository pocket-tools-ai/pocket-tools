export function validate(op, ctx) {
	const photo = ctx.get(op.payload.photo);
	return photo.type === 'add-photo' && photo.author === op.author;
}
