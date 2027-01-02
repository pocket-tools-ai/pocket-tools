export function mutate({ title, servings, ingredients = [], steps = [] }, ctx) {
	ctx.createOperation(ctx.topic('recipes'), 'add-recipe', {
		title: title.trim(),
		servings,
		ingredients: ingredients.map(({ name, quantity, unit }) => ({ name: name.trim(), ...(quantity && { quantity }), ...(unit?.trim() && { unit: unit.trim() }) })),
		steps: steps.map(step => step.trim()),
	});
	return { added: 1 };
}
