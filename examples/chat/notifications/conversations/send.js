export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Missatge nou', body: op.payload.text };
}
