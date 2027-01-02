const isBlank = text => text.trim().length === 0;

export function validate(op) {
	const { title, ingredients, steps } = op.payload;
	const texts = [title, ...ingredients.flatMap(({ name, unit = name }) => [name, unit]), ...steps];
	return !texts.some(isBlank) && op.blobs.length <= 1;
}
