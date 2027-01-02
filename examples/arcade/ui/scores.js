import { offerToIntroduceMyself } from './lib/profiles.js';
import { write } from './lib/screens.js';

// `scores` is what `queries/all-scores/` gives.

/** The best score of each player, the highest first. Of two alike, whoever had it first. */
export function rankingOf(scores) {
	const bestOfEach = new Map();
	for (const score of scores) {
		if (score.points <= (bestOfEach.get(score.player)?.points ?? 0)) continue;
		// Taken out first, so it goes behind those who already had as many.
		bestOfEach.delete(score.player);
		bestOfEach.set(score.player, score);
	}
	return [...bestOfEach.values()].sort((one, other) => other.points - one.points);
}

export const bestPointsOf = (scores, player) => rankingOf(scores).find(score => score.player === player)?.points ?? 0;

/** Those since Monday. Which week it is comes from the clocks, so a phone with a wrong one may miss it. */
export function ofThisWeek(scores) {
	const monday = new Date();
	monday.setHours(0, 0, 0, 0);
	monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7));
	const nextMonday = new Date(monday);
	nextMonday.setDate(monday.getDate() + 7);
	return scores.filter(({ writtenAt }) => writtenAt >= monday && writtenAt < nextMonday);
}

/** Resolves with whether it was written. */
export async function publishScore(points) {
	await offerToIntroduceMyself();
	return write('add-score', { points });
}
