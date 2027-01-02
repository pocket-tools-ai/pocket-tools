// Only whoever plays with its author follows this topic.
export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Enfonsar la flota', body: 'Volen jugar amb tu: posa els teus vaixells.' };
}
