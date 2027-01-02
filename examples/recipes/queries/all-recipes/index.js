// An edit says only what it changes, so two people changing different things of
// a recipe both keep what they did. A new picture is in its blobs.
export function query(_input, ctx) {
	const recipes = new Map();
	for (const { hash, type, payload, blobs } of ctx.operationsInOrder(ctx.topic('recipes'))) {
		const { recipe, after, withoutPicture, ...changes } = payload;
		if (type === 'add-recipe') recipes.set(hash, { ...payload, hash, ...(blobs[0] && { picture: blobs[0] }) });
		if (type === 'edit-recipe' && recipes.has(recipe)) {
			const { picture: pictureBefore, ...before } = recipes.get(recipe);
			const picture = withoutPicture ? undefined : (blobs[0] ?? pictureBefore);
			recipes.set(recipe, { ...before, ...changes, ...(picture && { picture }), lastEdit: hash });
		}
		if (type === 'remove-recipe') recipes.delete(recipe);
	}
	return [...recipes.values()];
}
