export function validate(op) {
	return op.payload.member !== op.author;
}
