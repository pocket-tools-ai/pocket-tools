// Only whoever plays with its author follows this topic.
export function notify(op, ctx) {
	if (op.author === ctx.me) return null;
	return { title: 'Enfonsar la flota', body: 'T’han disparat: mira si t’han tocat i torna-hi.' };
}
