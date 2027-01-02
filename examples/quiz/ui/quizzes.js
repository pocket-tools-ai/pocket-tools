import { myId, nameOf } from './lib/profiles.js';

/** From the most points to the fewest, each with its `place`, which is the same for those who are even. */
export function rankingOf(scores) {
	const placeOf = ({ points }) => 1 + scores.filter(other => other.points > points).length;
	return scores.map(score => ({ ...score, place: placeOf(score) })).sort((one, other) => one.place - other.place);
}

/** Someone's name where it is not in the middle of a sentence. */
export const nameOnItsOwn = (people, person) => (person === myId ? 'Tu' : nameOf(people, person));

export const pointsText = points => (points === 1 ? '1 punt' : `${points.toLocaleString('ca')} punts`);
