export function query({ closed }, ctx) {
	const me = ctx.me();
	const shown = ({ hash, author, question, kind, options, allowsSeveral, isClosed, votes }) => ({
		id: hash,
		question: question.trim(),
		kind,
		allows_several: allowsSeveral,
		closed: isClosed,
		asked_by_the_person: author === me,
		options: options.map((option, index) => ({ option: option.trim(), votes: votes.filter(vote => vote.options.includes(index)).length })),
		chosen_by_the_person: votes.find(vote => vote.author === me)?.options ?? [],
	});
	return { polls: ctx.query('all-polls').filter(poll => closed === undefined || poll.isClosed === closed).map(shown) };
}
