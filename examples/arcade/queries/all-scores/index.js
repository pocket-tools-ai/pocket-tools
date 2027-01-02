export function query(_input, ctx) {
	const scores = ctx.operationsInOrder(ctx.topic('scores')).filter(({ type }) => type === 'add-score');
	return scores.map(({ hash, author, payload, timestamp }) => ({ hash, player: author, points: payload.points, writtenAt: timestamp / 1000 }));
}
