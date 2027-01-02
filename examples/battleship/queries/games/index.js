export function query({ over }, ctx) {
	const { me, profiles } = ctx.query('people');
	const games = Object.keys(profiles)
		.filter(person => person !== me)
		.flatMap(other => ctx.query('matches-with', { other }).matches.map(match => ({ at: match.last.timestamp, game: { id: match.id, with: profiles[other].name, ...gameOf(match, me) } })));
	return {
		games: games
			.sort((one, other) => other.at - one.at)
			.map(({ game }) => game)
			.filter(game => over === undefined || game.over === over),
	};
}

function gameOf({ isOver, next, winner, isChecked }, me) {
	if (!isOver) return { over: false, my_turn: next === me };
	if (winner) return { over: true, result: winner === me ? 'won' : 'lost' };
	return isChecked ? { over: true, result: 'draw' } : { over: true };
}
