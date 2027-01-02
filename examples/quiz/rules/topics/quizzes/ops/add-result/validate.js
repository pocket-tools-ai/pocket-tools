export function validate(op, ctx) {
	const players = op.payload.scores.map(({ player }) => player);
	return (
		ctx.get(op.payload.quiz).type === 'add-quiz' &&
		new Set(players).size === players.length &&
		// Whoever hosts gives the points, and does not play.
		!players.includes(op.author)
	);
}
