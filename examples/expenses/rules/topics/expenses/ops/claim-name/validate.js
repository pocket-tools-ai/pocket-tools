export function validate(op) {
	const { name } = op.payload;
	return name.trim() === name;
}
