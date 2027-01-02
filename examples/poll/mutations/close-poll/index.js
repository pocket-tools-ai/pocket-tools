export function mutate({ poll }, ctx) {
	const open = ctx.query('all-polls').find(({ hash }) => hash === poll);
	if (open) ctx.createOperation(ctx.topic('polls'), 'close-poll', { poll, votes: open.votes.map(({ hash }) => hash) });
}
