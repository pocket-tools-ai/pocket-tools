export function mutate({ quiz }, ctx) {
	ctx.createOperation(ctx.topic('quizzes'), 'remove-quiz', { quiz });
}
