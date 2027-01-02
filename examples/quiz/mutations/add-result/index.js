export function mutate(result, ctx) {
	ctx.createOperation(ctx.topic('quizzes'), 'add-result', result);
}
