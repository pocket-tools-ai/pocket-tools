import { mutate, query } from './__api.js';
import { newSalt } from './fleet.js';
import { myId } from './lib/profiles.js';
import { write } from './lib/screens.js';

const redraws = new Set();
const redrawAll = () => redraws.forEach(redraw => redraw());

/** For a component that shows matches. */
export function redrawWithMatches({ $update, $onMounted, $onBeforeUnmount }) {
	$onMounted(() => redraws.add($update));
	$onBeforeUnmount(() => redraws.delete($update));
}

/** Follows a query for as long as the tool is open. Resolves once it has answered. */
export const follow = (name, input, onOutput) =>
	new Promise((resolve, reject) => {
		const onError = error => {
			console.error(error);
			reject(error);
		};
		query(name, input, { onError }).subscribe(output => {
			onOutput(output);
			redrawAll();
			resolve();
		});
	});

// ---- What was played ----

// Followed whatever the screen: a shot is answered as soon as this device sees it.
const playedWith = new Map();
const following = new Map();

/** What this person and another have played: `now` is the last match, going on or over. */
export function historyWith(other) {
	const matches = playedWith.get(other) ?? [];
	const wonBy = person => matches.filter(({ isOver, winner }) => isOver && winner === person).length;
	return { now: matches.at(-1) ?? null, previous: matches.at(-2) ?? null, mine: wonBy(myId), theirs: wonBy(other) };
}

export function followMatchesWith(other) {
	if (!following.has(other)) {
		following.set(other, follow('matches-with', { other }, ({ matches }) => playedWith.set(other, matches)));
		query('owed-to', { other }).subscribe(owed => owed.length > 0 && writeWhatIsOwedTo(other));
	}
	return following.get(other);
}

const TRY_AGAIN_MS = 3000;

// Nobody asked for it, so nobody is told that it failed: the match says that it
// waits, and it is tried again.
function writeWhatIsOwedTo(other) {
	mutate('write-what-is-owed', { other }).catch(error => {
		console.warn(error);
		setTimeout(() => writeWhatIsOwedTo(other), TRY_AGAIN_MS);
	});
}

// ---- What the person does ----

export const isGoingOn = match => match !== null && !match.isOver;
export const isMyTurn = match => isGoingOn(match) && match.next === myId;
/** Someone started it, and this person has not placed their ships. */
export const isRequest = match => isMyTurn(match) && !match.isJoined;
export const canShoot = match => isMyTurn(match) && match.isJoined && match.last.type !== 'shoot';

/** Joins the match that the other started, or starts one. Resolves with whether it was written. */
export const playWith = (other, ships) => write('play-with', { other, ships, salt: newSalt() });

export const shootAt = (other, cell) => write('shoot', { other, cell });
