export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Votació nova', body: op.payload.question };
}
