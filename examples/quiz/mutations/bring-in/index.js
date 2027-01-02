export function mutate({ original }, ctx) {
	if (ctx.operationsInOrder(ctx.topic('quizzes')).length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	writeAll(ctx.queryTool('export-quizzes', {}, { tool: original }), ctx);
}

function writeAll({ quizzes }, ctx) {
	for (const quiz of quizzes) ctx.createOperation(ctx.topic('quizzes'), 'add-quiz', quiz);
}
