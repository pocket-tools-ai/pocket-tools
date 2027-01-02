/** To compare what people type: with neither accents nor capitals. */
export const plainText = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();

export const hasInTitleOrIngredients = (recipe, text) =>
	[recipe.title, ...recipe.ingredients.map(({ name }) => name)].some(words => plainText(words).includes(plainText(text)));

export const peopleText = servings => (servings === 1 ? '1 persona' : `${servings} persones`);

export const byTitle = (a, b) => a.title.localeCompare(b.title, 'ca');
