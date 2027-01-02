export function validate(op) {
	return op.payload.update.length % 4 === 0 && op.blobs.length === 0;
}
