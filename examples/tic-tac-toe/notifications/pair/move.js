// Only whoever plays with its author follows this topic.
export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Tres en ratlla', body: 'Han fet una jugada: mira com va la partida.' };
}
