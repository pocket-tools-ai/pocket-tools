export function mutate({ other, ships, salt }, ctx) {
	const me = ctx.me();
	const { topic, matches } = ctx.query('matches-with', { other });
	const now = matches.at(-1);
	const isRequest = now && !now.isOver && !now.isJoined && now.next === me;
	if (now && !now.isOver && !isRequest) return;
	const fleet = ctx.query('promise-of', { ships, salt });
	// Where nobody else is, so that they are still here when the tool opens again.
	const [mine] = ctx.listTopics().filter(({ kind, topicType }) => kind === 'space' && topicType === 'fleets').map(({ id }) => id).sort();
	ctx.createOperation(mine ?? ctx.createSpace('fleets'), 'keep-fleet', { fleet, ships, salt });
	ctx.createOperation(topic, isRequest ? 'join' : 'start', { fleet, ...(now && { after: now.last.hash }) });
}
