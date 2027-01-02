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

const gameOf = ({ over, winner }, me) => (over ? { over, result: winner === me ? 'won' : 'lost' } : { over });
