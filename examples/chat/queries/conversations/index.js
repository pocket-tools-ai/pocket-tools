export function query(_input, ctx) {
	const { me, profiles } = ctx.query('people');
	const conversations = ctx
		.query('my-conversations')
		.map(id => ({ id, ...ctx.query('newest-of', { conversation: id, count: 30 }), ...ctx.query('group-of', { conversation: id }) }))
		.filter(({ isIn }) => isIn);
	return {
		conversations: conversations.map(({ id, members, name, isGroup }) => {
			const people = members.filter(({ member }) => member !== me).map(({ member }) => profiles[member]?.name || 'algú');
			return { id, title: name ?? people.join(', '), group: isGroup || members.length > 2, people };
		}),
	};
}
