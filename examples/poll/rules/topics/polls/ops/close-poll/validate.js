export function validate(op, ctx) {
	const poll = ctx.get(op.payload.poll);
	if (poll.type !== 'add-poll' || poll.author !== op.author) return false;
	const votes = op.payload.votes.map(hash => ctx.get(hash));
	const areOfThisPoll = votes.every(({ type, payload }) => type === 'vote' && payload.poll === op.payload.poll);
	const isOnePerPerson = new Set(votes.map(({ author }) => author)).size === votes.length;
	return areOfThisPoll && isOnePerPerson;
}
