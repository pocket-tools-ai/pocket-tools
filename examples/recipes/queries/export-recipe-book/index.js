// Photos weigh: few enough for one answer.
const RECIPES_AT_ONCE = 5;

export function query({ from = 0 }, ctx) {
	const all = ctx.query('all-recipes');
	const end = from + RECIPES_AT_ONCE;
	const recipes = all.slice(from, end).map(({ title, servings, ingredients, steps, picture }) => ({ title, servings, ingredients, steps, ...photoOf(picture, ctx) }));
	return { recipes, ...(end < all.length && { next: end }) };
}

function photoOf(picture, ctx) {
	if (!picture) return {};
	try {
		return { photo: ctx.readBlob(picture) };
	} catch {
		// It has not reached this device: the recipe goes without it.
		return {};
	}
}
