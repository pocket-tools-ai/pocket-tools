// A stroke is seen by the others while it is drawn, in short-lived messages.
// Once lifted it is an operation, which takes the place of the one that starts
// at the same point.
import { get, onEphemeral, query, sendEphemeral } from './__api.js';

const topicOfDrawing = await get(query('topic-of-drawing'));

const SEND_EVERY_MS = 80;
// A second finger may still be coming, and then nothing was being drawn.
const FIRST_AFTER_MS = 150;
// A finger that stays still is there yet.
const STILL_HERE_EVERY_MS = 1000;
const GONE_AFTER_MS = 3000;
// As many as fit in the 4 kB of a message.
const MOST_POINTS_AT_ONCE = 120;

/** Tells the others of a stroke as its `points` grow. */
export function tellAsItIsDrawn(board, { color, width, points }) {
	const began = performance.now();
	let told = 0;
	let toldAt = null;
	const tell = () => {
		const message = { board, color, width, start: points[0].slice(0, 2), from: told, points: points.slice(told, told + MOST_POINTS_AT_ONCE) };
		told += message.points.length;
		toldAt = performance.now();
		// One lost is a corner cut until the operation comes.
		sendEphemeral(topicOfDrawing, 'drawing', message).catch(console.warn);
	};
	const timer = setInterval(() => {
		const now = performance.now();
		if (toldAt === null ? now - began >= FIRST_AFTER_MS : told < points.length || now - toldAt >= STILL_HERE_EVERY_MS) tell();
	}, SEND_EVERY_MS);
	return {
		hasTold: () => toldAt !== null,
		stop: () => clearInterval(timer),
		tellTheRest() {
			clearInterval(timer);
			while (told < points.length) tell();
		},
	};
}

/** What the others are drawing on a board now. */
export function followOthersDrawing(board, onChange) {
	const strokes = new Map();
	const lastHeard = new Map();
	const isRecent = heardAt => performance.now() - heardAt < GONE_AFTER_MS;

	const forgetWhoStopped = () => {
		const countNow = () => strokes.size + lastHeard.size;
		const before = countNow();
		for (const [key, { heardAt }] of strokes) if (!isRecent(heardAt)) strokes.delete(key);
		for (const [person, heardAt] of lastHeard) if (!isRecent(heardAt)) lastHeard.delete(person);
		if (countNow() < before) onChange();
	};

	const stopHearing = onEphemeral(topicOfDrawing, ({ author, payload: { start, from, points, ...stroke } }) => {
		if (stroke.board !== board) return;
		const key = `${author} ${start}`;
		const had = strokes.get(key)?.points ?? [];
		// Overtaken on its way by a later one.
		if (from < had.length) return;
		const heardAt = performance.now();
		// A new list, for how to draw the one before is remembered by it.
		strokes.set(key, { ...stroke, points: [...had, ...points], heardAt });
		lastHeard.set(author, heardAt);
		setTimeout(forgetWhoStopped, GONE_AFTER_MS);
		onChange();
	});

	return {
		stop: stopHearing,
		people: () => [...lastHeard.keys()],
		strokes: () => [...strokes.values()].filter(({ points }) => points.length > 0),
		forgetLifted(lifted) {
			if (strokes.size === 0) return;
			for (const { author, points } of lifted) strokes.delete(`${author} ${points[0].slice(0, 2)}`);
		},
	};
}
