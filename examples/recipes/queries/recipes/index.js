const plainText = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();

export function query({ ingredient = '' }, ctx) {
	const wanted = plainText(ingredient);
	const hasIt = ({ ingredients }) => !wanted || ingredients.some(({ name }) => plainText(name).includes(wanted));
	return { recipes: ctx.query('all-recipes').filter(hasIt).map(({ hash, title, servings, ingredients }) => ({ id: hash, title, servings, ingredients })) };
}
