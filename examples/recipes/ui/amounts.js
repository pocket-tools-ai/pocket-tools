const MOST = 100000;

/** From what someone typed, `1,5`, `1.5` or `1.500`, which is a thousand and a half: `undefined` for nothing, and `NaN` for what is no quantity. */
export function quantityFrom(typed) {
	const hasThousands = /^[1-9]\d{0,2}(\.\d{3})+(,\d+)?$/.test(typed.trim());
	const text = (hasThousands ? typed.replaceAll('.', '') : typed).trim().replace(',', '.');
	if (text === '') return undefined;
	const quantity = /^(\d+\.?\d*|\.\d+)$/.test(text) ? Number(text) : NaN;
	return quantity > 0 && quantity <= MOST ? quantity : NaN;
}

export const quantityToType = quantity => (quantity === undefined ? '' : String(quantity).replace('.', ','));

export const amountText = ({ quantity, unit }) =>
	[quantity?.toLocaleString('ca', { maximumFractionDigits: 3 }), unit].filter(Boolean).join(' ');

// Nobody weighs 333.33 g.
const roundedToCook = quantity => (quantity < 1000 ? Number(quantity.toPrecision(3)) : Math.round(quantity));

/** The ingredients of a recipe for as many people as `servings`. */
export function ingredientsFor(servings, recipe) {
	if (servings === recipe.servings) return recipe.ingredients;
	return recipe.ingredients.map(({ quantity, ...ingredient }) =>
		quantity === undefined ? ingredient : { ...ingredient, quantity: roundedToCook((quantity * servings) / recipe.servings) },
	);
}
