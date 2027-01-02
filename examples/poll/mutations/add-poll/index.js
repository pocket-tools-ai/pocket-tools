export function mutate({ question, options, kind = 'text', allows_several = false }, ctx) {
	ctx.createOperation(ctx.topic('polls'), 'add-poll', { question: question.trim(), kind, options: options.map(option => option.trim()), allowsSeveral: allows_several });
	return { added: 1 };
}
