const isBlank = text => text.trim().length === 0;

export function validate(op, ctx) {
	const { recipe, after, ...changes } = op.payload;
	if (ctx.get(recipe).type !== 'add-recipe') return false;
	if (after !== undefined) {
		const earlier = ctx.get(after);
		if (earlier.type !== 'edit-recipe' || earlier.payload.recipe !== recipe) return false;
	}
	// A new picture is in the blobs, and nowhere in the payload.
	const pictures = op.blobs.length;
	if (pictures > 1 || (pictures === 1 && changes.withoutPicture)) return false;
	if (pictures === 0 && Object.keys(changes).length === 0) return false;
	const { title = 'unchanged', ingredients = [], steps = [] } = changes;
	const texts = [title, ...ingredients.flatMap(({ name, unit = name }) => [name, unit]), ...steps];
	return !texts.some(isBlank);
}
