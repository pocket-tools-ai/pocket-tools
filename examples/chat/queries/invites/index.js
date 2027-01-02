export function query(_input, ctx) {
	const me = ctx.me();
	const followed = new Set(ctx.listTopics().map(({ id }) => id));
	const invites = ctx.operationsInOrder(ctx.topic('people')).filter(({ type, payload }) => type === 'invite' && payload.member === me);
	return [...new Set(invites.map(({ payload }) => payload.conversation))].filter(conversation => !followed.has(conversation));
}
