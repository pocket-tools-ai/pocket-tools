// Who has the tool open, and who of them waits to race with others. Each says
// it of themselves, whole, every little while, so nothing is kept, a lost
// message is made up for by the next, and who leaves is soon missed.
import { onEphemeral, readOnly, sendEphemeral } from './__api.js';
import { circuitWithId } from './circuits.js';
import { myId } from './lib/profiles.js';
import { topicOfRaces } from './topic-of-races.js';

export const MOST_RACERS = 6;
const SAY_EVERY_MS = 1000;
const SAY_WHEN_NOT_WAITING_EVERY_MS = 4000;
const GONE_AFTER_MS = 10_000;
const STOPPED_WAITING_AFTER_MS = 3500;

const heardFrom = new Map();
const listeners = new Set();
const tellListeners = () => listeners.forEach(listener => listener());

let myRoom = null;
let saidAt = -Infinity;

function sayIAmHere() {
	saidAt = performance.now();
	sendEphemeral(topicOfRaces, 'here', myRoom ? { room: myRoom } : {}).catch(console.warn);
}

export function enterRoom(host, circuit) {
	myRoom = { host, circuit: circuit.id };
	sayIAmHere();
	tellListeners();
}

export function leaveRoom() {
	if (!myRoom) return;
	myRoom = null;
	sayIAmHere();
	tellListeners();
}

const msSinceHeard = person => performance.now() - heardFrom.get(person).at;
export const peopleHere = () => [...heardFrom.keys()].filter(person => msSinceHeard(person) < GONE_AFTER_MS);

const roomOf = person => {
	if (person === myId) return myRoom;
	return heardFrom.has(person) && msSinceHeard(person) < STOPPED_WAITING_AFTER_MS ? heardFrom.get(person).room : null;
};

/** The room of that host, `{ host, circuit, racers }`, the host first, or `null` if they do not wait. */
export function roomHostedBy(host) {
	const hosted = roomOf(host);
	const circuit = hosted?.host === host && circuitWithId(hosted.circuit);
	if (!circuit) return null;
	const guests = [...heardFrom.keys(), myId].filter(person => person !== host && roomOf(person)?.host === host);
	return { host, circuit, racers: [host, ...guests].slice(0, MOST_RACERS) };
}

export const roomsOfOthers = () => peopleHere().map(roomHostedBy).filter(Boolean);

/** Calls `onChange` when something is heard, and every second, since only time tells who has gone. */
export function redrawWithRooms({ $update, $onMounted, $onBeforeUnmount }) {
	$onMounted(() => listeners.add($update));
	$onBeforeUnmount(() => listeners.delete($update));
}

export const followRooms = listener => listeners.add(listener);

/** Calls `onStart` with the race of the host this person waits for, once it starts with them in it. */
export function followStart(onStart) {
	return onEphemeral(topicOfRaces, ({ author, type, payload }) => {
		if (type !== 'start' || author !== myRoom?.host || author !== payload.racers[0]) return;
		const circuit = circuitWithId(payload.circuit);
		if (circuit && payload.racers.includes(myId)) onStart({ ...payload, id: payload.race, circuit });
	});
}

if (!readOnly) {
	onEphemeral(topicOfRaces, ({ author, type, payload }) => {
		if (type !== 'here') return;
		heardFrom.set(author, { at: performance.now(), room: payload.room ?? null });
		tellListeners();
	});
	setInterval(() => {
		const isTime = performance.now() - saidAt >= (myRoom ? SAY_EVERY_MS : SAY_WHEN_NOT_WAITING_EVERY_MS) - 50;
		if (!document.hidden && isTime) sayIAmHere();
		tellListeners();
	}, SAY_EVERY_MS);
	sayIAmHere();
}
