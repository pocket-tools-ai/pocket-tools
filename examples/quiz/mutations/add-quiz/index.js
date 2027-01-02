const inOneLine = text => text.trim().replace(/\s+/g, ' ');

export function mutate({ title, questions }, ctx) {
	ctx.createOperation(ctx.topic('quizzes'), 'add-quiz', {
		title: inOneLine(title),
		questions: questions.map(({ text, answers, right, seconds }) => ({ text: inOneLine(text), answers: answers.map(inOneLine), right, seconds })),
	});
	return { added: 1 };
}
