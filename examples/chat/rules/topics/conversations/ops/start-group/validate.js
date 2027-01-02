export function validate(op) {
	const { name } = op.payload;
	return (name === undefined || name.trim().length > 0) && op.blobs.length <= 1;
}
