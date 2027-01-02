// Only whoever plays with its author follows this topic.
export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Pong', body: 'T’esperen per jugar. Obre-ho ara.' };
}
