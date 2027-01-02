// The latest vote of each person counts, until the poll is closed: then, those
// that closing it named. No clock could say which came before, and so nobody's
// changes a result that all have seen.
export function query(_input, ctx) {
	const polls = new Map();
	const everyVote = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('polls'))) {
		if (type === 'add-poll') polls.set(hash, { ...payload, hash, author, latestVotes: new Map(), closedWith: null });
		if (type === 'remove-poll') polls.delete(payload.poll);
		const poll = polls.get(payload.poll);
		if (type === 'vote') {
			const vote = { hash, author, options: payload.options };
			everyVote.set(hash, vote);
			poll?.latestVotes.set(author, vote);
		}
		if (type === 'close-poll' && poll) poll.closedWith ??= payload.votes;
	}
	return [...polls.values()].reverse().map(({ latestVotes, closedWith, ...poll }) => ({
		...poll,
		isClosed: closedWith !== null,
		// Each person's operations arrive on their own, so one of the votes named
		// may still be on its way.
		votes: closedWith ? closedWith.flatMap(hash => everyVote.get(hash) ?? []) : [...latestVotes.values()],
	}));
}
