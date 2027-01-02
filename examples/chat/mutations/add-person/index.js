export function mutate({ conversation, person, access, tells }, ctx) {
	ctx.createOperation(ctx.topic('people'), 'invite', { conversation, member: person });
	const added = ctx.addMember(conversation, ctx.query('bundles')[person], access);
	// Anyone can publish anyone's bundle as theirs.
	if (added !== person) throw new Error('the bundle is someone else’s');
	if (tells) ctx.createOperation(conversation, 'tell-membership', { change: 'added', member: person, ...afterLastOf(conversation, ctx) });
}

// Naming the last one seen keeps it after that, whatever the clocks say.
function afterLastOf(conversation, ctx) {
	const last = ctx.query('newest-of', { conversation, count: 30 }).shown.at(-1);
	return last ? { after: last.hash } : {};
}
