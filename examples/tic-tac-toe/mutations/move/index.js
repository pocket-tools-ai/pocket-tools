export function mutate({ other, cell, another }, ctx) {
	const { topic, matches } = ctx.query('matches-with', { other });
	const now = matches.at(-1);
	if (!now || (now.over && another)) {
		const start = ctx.createOperation(topic, 'start', now ? { after: now.last.hash } : {});
		ctx.createOperation(topic, 'move', { after: start.hash, cell });
		return;
	}
	if (!now.over && now.next === ctx.me() && now.board[cell] === null) ctx.createOperation(topic, 'move', { after: now.last.hash, cell });
}
