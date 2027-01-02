export function mutate({ conversation, person }, ctx) {
	const change = person === ctx.me() ? { change: 'left' } : { change: 'removed', member: person };
	// Told before, since nothing reaches them after.
	ctx.createOperation(conversation, 'tell-membership', { ...change, ...afterLastOf(conversation, ctx) });
	ctx.removeMember(conversation, person);
}

// Naming the last one seen keeps it after that, whatever the clocks say.
function afterLastOf(conversation, ctx) {
	const last = ctx.query('newest-of', { conversation, count: 30 }).shown.at(-1);
	return last ? { after: last.hash } : {};
}
