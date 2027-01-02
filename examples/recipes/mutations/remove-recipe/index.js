export function mutate({ recipe }, ctx) {
	ctx.createOperation(ctx.topic('recipes'), 'remove-recipe', { recipe });
}
