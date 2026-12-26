export function validate(op) {
	return op.payload.name.trim().length > 0 && op.blobs.length <= 1;
}
