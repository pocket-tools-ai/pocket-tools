// The best of each player, the highest first. Of two alike, whoever had it first.
export function query(_input, ctx) {
	const { me, profiles } = ctx.query('people');
	const bestOfEach = new Map();
	for (const score of ctx.query('all-scores')) {
		if (score.points <= (bestOfEach.get(score.player)?.points ?? 0)) continue;
		// Taken out first, so it goes behind those who already had as many.
		bestOfEach.delete(score.player);
		bestOfEach.set(score.player, score);
	}
	const ranking = [...bestOfEach.values()].sort((one, other) => other.points - one.points);
	return { scores: ranking.map(({ hash, player, points }) => ({ id: hash, name: profiles[player]?.name ?? '', points, by_the_person: player === me })) };
}
