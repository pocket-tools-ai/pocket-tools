export function query(_input, ctx) {
	const quizzes = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('quizzes'))) {
		const { quiz: about, ...said } = payload;
		if (type === 'add-quiz') quizzes.set(hash, { ...said, hash, author, results: [] });
		if (type === 'remove-quiz') quizzes.delete(about);
		const quiz = quizzes.get(about);
		if (type === 'edit-quiz' && quiz) Object.assign(quiz, said);
		if (type === 'add-result' && quiz) quiz.results.unshift({ hash, scores: said.scores });
	}
	return [...quizzes.values()].reverse();
}
