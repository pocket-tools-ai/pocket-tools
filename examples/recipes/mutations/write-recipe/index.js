export function mutate({ picture, ...recipe }, ctx) {
	const recipes = ctx.topic('recipes');
	ctx.createOperation(recipes, 'add-recipe', recipe, { blobs: picture ? [ctx.storeBlob(picture, { topic: recipes })] : [] });
}
