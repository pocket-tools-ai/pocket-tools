export function mutate(changes, ctx) {
	ctx.createOperation(ctx.topic('quizzes'), 'edit-quiz', changes);
}
