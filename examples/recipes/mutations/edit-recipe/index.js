// It names the edit it follows, and so stays after it whatever the clocks say.
export function mutate({ recipe, picture, ...changes }, ctx) {
	const recipes = ctx.topic('recipes');
	const after = ctx.query('all-recipes').find(({ hash }) => hash === recipe)?.lastEdit;
	ctx.createOperation(recipes, 'edit-recipe', { recipe, ...changes, ...(after && { after }) }, { blobs: picture ? [ctx.storeBlob(picture, { topic: recipes })] : [] });
}
