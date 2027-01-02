// Only whoever plays with its author follows this topic.
export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Enfonsar la flota', body: 'S’ha acabat la partida: mira on eren els vaixells.' };
}
