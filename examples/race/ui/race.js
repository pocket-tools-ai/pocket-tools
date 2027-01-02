// A race going on: the clock, this person's car and laps, and the others' cars
// as their phones tell. There is no referee: each one's phone says where they
// are and when they finished. What is drawn is in `scene.js`.
import { onEphemeral, sendEphemeral } from './__api.js';
import { LAPS } from './circuits.js';
import { drive, newCar, rollOut } from './driving.js';
import { followPath } from './laps.js';
import { myId } from './lib/profiles.js';
import { topicOfRaces } from './topic-of-races.js';

export const COUNTDOWN_MS = 4000;
const SAY_EVERY_MS = 100;
const SAY_START_EVERY_MS = 300;
// Once finished, only so that whoever missed it gets to know.
const SAY_FINISHED_EVERY_MS = 500;
const GONE_AFTER_MS = 4000;
// Without word from a car for longer than this, it waits where it is.
const LONGEST_GUESS_SECONDS = 1;
const CATCHES_UP_PER_SECOND = 8;
// After a pause, such as the phone locked, the car goes on from where it was.
const LONGEST_DRIVE_SECONDS = 0.25;
const STEP_SECONDS = 1 / 60;

const placeOnGrid = slot => ({ distance: -8 - 6 * slot, offset: slot % 2 === 0 ? -2.8 : 2.8 });

let currentRace = null;
export const raceNow = () => currentRace;

/** The one before, if any, is over. The first of `racers` is the host. */
export function beginRace({ circuit, racers = [myId], id = Math.random().toString(36).slice(2), startsIn = COUNTDOWN_MS }) {
	endRace(currentRace);
	const others = racers
		.map((person, slot) => ({ person, slot, car: newCar(placeOnGrid(slot)), heard: null }))
		.filter(({ person }) => person !== myId);
	const slot = racers.indexOf(myId);
	currentRace = {
		id,
		circuit,
		racers,
		others,
		slot,
		car: newCar(placeOnGrid(slot)),
		// From the green light, in milliseconds: before it, it is negative.
		clock: -startsIn,
		greenLightAt: performance.now() + startsIn,
		lapStartedAt: 0,
		path: [],
		laps: [],
		finishedIn: null,
	};
	if (others.length > 0) currentRace.stopTalking = talkWithOthers(currentRace);
	return currentRace;
}

export function endRace(race) {
	race?.stopTalking?.();
	if (race && race === currentRace) currentRace = null;
}

// ---- What the phones tell each other ----

const send = (type, payload) => sendEphemeral(topicOfRaces, type, payload).catch(console.warn);
const rounded = (value, decimals) => Number(value.toFixed(decimals));

function talkWithOthers(race) {
	const lastSaid = {};
	const isTimeTo = (what, everyMs) => {
		const now = performance.now();
		if (now - (lastSaid[what] ?? -Infinity) < everyMs) return false;
		lastSaid[what] = now;
		return true;
	};
	const [host] = race.racers;

	const say = () => {
		if (race.clock < 0 && host === myId && isTimeTo('start', SAY_START_EVERY_MS)) {
			send('start', { race: race.id, circuit: race.circuit.id, racers: race.racers, startsIn: Math.round(-race.clock) });
		}
		if (!isTimeTo('car', race.finishedIn === null ? 0 : SAY_FINISHED_EVERY_MS)) return;
		const { distance, offset, angle, speed } = race.car;
		send('car', {
			race: race.id,
			distance: rounded(distance, 2),
			offset: rounded(offset, 2),
			angle: rounded(angle, 3),
			speed: rounded(speed, 2),
			...(race.finishedIn !== null && { finishedIn: race.finishedIn }),
		});
	};

	// Anyone who has the tool can send a message, and one can overtake another:
	// cars only go forward, so what is behind what was known is older.
	const hear = ({ author, type, payload }) => {
		if (payload.race !== race.id) return;
		// The one that took least to arrive is the nearest to the host's clock.
		if (type === 'start' && author === host && race.clock < 0) race.clock = Math.max(race.clock, -payload.startsIn);
		const other = race.others.find(({ person }) => person === author);
		if (type !== 'car' || !other || payload.distance < (other.heard?.distance ?? -Infinity)) return;
		other.heard = { ...payload, at: performance.now() };
	};

	const stopHearing = onEphemeral(topicOfRaces, hear);
	const saying = setInterval(say, SAY_EVERY_MS);
	return () => {
		stopHearing();
		clearInterval(saying);
	};
}

export const hasGone = (race, { heard }) => performance.now() - (heard?.at ?? race.greenLightAt) > GONE_AFTER_MS;

// Between a message and the next the car goes on as it went, and then towards
// where the message says, so that it never jumps, nor goes back.
function moveOther({ car, heard }, seconds) {
	if (!heard) return;
	const secondsSinceHeard = Math.min(LONGEST_GUESS_SECONDS, (performance.now() - heard.at) / 1000);
	const nearer = 1 - Math.exp(-CATCHES_UP_PER_SECOND * seconds);
	const guessed = secondsSinceHeard < LONGEST_GUESS_SECONDS ? car.distance + car.speed * seconds : car.distance;
	const target = heard.distance + heard.speed * secondsSinceHeard;
	car.distance = Math.max(car.distance, guessed + (target - guessed) * nearer);
	for (const what of ['offset', 'angle', 'speed']) car[what] += (heard[what] - car[what]) * nearer;
}

// ---- Moving on ----

function driveUntil(clock, race, controls, seconds) {
	const { car, circuit } = race;
	const before = car.distance;
	drive(car, circuit, controls, seconds);
	const inLap = distance => distance - race.laps.length * circuit.length;
	const overshoot = inLap(car.distance) - circuit.length;
	if (overshoot < 0) return followPath(race.path, { ...car, distance: inLap(car.distance) }, clock - race.lapStartedAt);

	const crossedAt = Math.round(clock - (overshoot / (car.distance - before)) * seconds * 1000);
	const time = crossedAt - race.lapStartedAt;
	followPath(race.path, { ...car, distance: circuit.length }, time);
	race.laps.push({ time, path: race.path });
	race.path = [];
	race.lapStartedAt = crossedAt;
	if (race.laps.length === LAPS) race.finishedIn = crossedAt;
	else followPath(race.path, { ...car, distance: 0 }, 0);
}

/** `seconds` is what the clock moves on, however long it was. */
export function advanceRace(race, controls, seconds) {
	race.clock += seconds * 1000;
	for (const other of race.others) moveOther(other, seconds);
	if (race.clock <= 0) return;
	let left = Math.min(seconds, race.clock / 1000, LONGEST_DRIVE_SECONDS);
	while (left > 0 && race.finishedIn === null) {
		const step = Math.min(left, STEP_SECONDS);
		left -= step;
		driveUntil(race.clock - left * 1000, race, controls, step);
	}
	if (left > 0) rollOut(race.car, race.circuit, left);
}

/** Everyone in it, the first one first: those who finished, by their time, and then those furthest on. */
export function standingsOf(race) {
	const everyone = [
		{ person: myId, slot: race.slot, distance: race.car.distance, finishedIn: race.finishedIn, hasGone: false },
		...race.others.map(other => ({
			person: other.person,
			slot: other.slot,
			// Its car is only moved while the race is on screen.
			distance: Math.max(other.car.distance, other.heard?.distance ?? -Infinity),
			finishedIn: other.heard?.finishedIn ?? null,
			hasGone: hasGone(race, other),
		})),
	];
	return everyone.sort((one, other) => (one.finishedIn ?? Infinity) - (other.finishedIn ?? Infinity) || other.distance - one.distance);
}
