// The rules of the game, with nothing of how it looks: a flea runs round a
// sleeping sheep, and jumps straight out to the next. Lengths are in units of
// a scene 360 wide with the middle at 0, and up is less `y`, as on a canvas.

/** 240 a second is a whole number of steps in each frame at 60 and at 120. */
export const STEP_SECONDS = 1 / 240;

const JUMP_SPEED = 900;
const GRAVITY = 1500;
// A jump that looks as if it touched has touched.
const FLEA_REACH = 9;
const FARTHEST_SIDE = 210;
const FARTHEST_JUMP = 640;
const SHEEP_AHEAD = 5;
const TURN = 2 * Math.PI;

const between = (from, to) => from + Math.random() * (to - from);
const within = (from, to, value) => Math.min(to, Math.max(from, value));
// Fast at first and then less and less, so that it never becomes impossible.
const goingFrom = (first, last, number) => last + (first - last) * Math.exp(-number / 22);

function sheepAfter(previous) {
	const number = previous.number + 1;
	const isBlack = number > 4 && Math.random() < 0.15;
	return {
		number,
		isBlack,
		x: within(-110, 110, previous.x + between(-130, 130)),
		y: previous.y - between(170, 210),
		radius: goingFrom(50, 33, number),
		runSpeed: goingFrom(2, 4, number) * (Math.random() < 0.5 ? -1 : 1),
		lapsAsleep: goingFrom(2.6, 1.3, number) * (isBlack ? 0.65 : 1),
		wakefulness: 0,
	};
}

function addSheepAhead({ sheep }, number) {
	while (sheep.at(-1).number < number + SHEEP_AHEAD) sheep.push(sheepAfter(sheep.at(-1)));
}

export function newGame() {
	// The first one never wakes: there is time to see how it goes.
	const first = { number: 0, isBlack: false, x: 0, y: 0, radius: 50, runSpeed: 2, lapsAsleep: Infinity, wakefulness: 0 };
	const game = { sheep: [first], flea: { sheep: first, angle: Math.PI / 2 }, points: 0, centredInARow: 0, isOver: false };
	putOnSheep(game.flea);
	addSheepAhead(game, 0);
	return game;
}

function putOnSheep(flea) {
	flea.x = flea.sheep.x + Math.cos(flea.angle) * flea.sheep.radius;
	flea.y = flea.sheep.y + Math.sin(flea.angle) * flea.sheep.radius;
}

/** Whether it jumped: in the air there is nothing to jump from. */
export function jump({ flea, isOver }) {
	if (isOver || !flea.sheep) return false;
	flea.sheep.wakefulness = 0;
	Object.assign(flea, {
		from: flea.sheep,
		sheep: null,
		vx: Math.cos(flea.angle) * JUMP_SPEED,
		vy: Math.sin(flea.angle) * JUMP_SPEED,
	});
	return true;
}

function throwOff(game) {
	const { flea } = game;
	Object.assign(flea, { from: flea.sheep, sheep: null, vx: Math.cos(flea.angle) * 220, vy: -520 });
	game.isOver = true;
	return { type: 'woke', sheep: flea.from };
}

function land(game, sheep) {
	const { flea } = game;
	const offCentre = Math.abs((sheep.x - flea.x) * flea.vy - (sheep.y - flea.y) * flea.vx) / JUMP_SPEED;
	const isCentred = offCentre < sheep.radius * 0.35;
	const passed = sheep.number - flea.from.number;
	game.centredInARow = isCentred ? game.centredInARow + 1 : 0;
	const gained = passed + (sheep.isBlack ? 2 : 0) + Math.min(4, game.centredInARow);
	game.points += gained;
	Object.assign(flea, { sheep, angle: Math.atan2(flea.y - sheep.y, flea.x - sheep.x) });
	putOnSheep(flea);
	addSheepAhead(game, sheep.number);
	// The one just left can still be seen, those before it cannot.
	game.sheep = game.sheep.filter(({ number }) => number >= flea.from.number - 1);
	return { type: 'landed', sheep, gained, passed, isCentred, centredInARow: game.centredInARow };
}

/** One step of the game, and what happened in it if something did: `landed`, `woke` or `missed`. */
export function step(game) {
	const { flea } = game;
	if (flea.sheep) {
		flea.angle += flea.sheep.runSpeed * STEP_SECONDS;
		putOnSheep(flea);
		flea.sheep.wakefulness += (Math.abs(flea.sheep.runSpeed) * STEP_SECONDS) / TURN / flea.sheep.lapsAsleep;
		return flea.sheep.wakefulness >= 1 ? throwOff(game) : null;
	}
	flea.x += flea.vx * STEP_SECONDS;
	flea.y += flea.vy * STEP_SECONDS;
	if (game.isOver) {
		flea.vy += GRAVITY * STEP_SECONDS;
		return null;
	}
	const reached = game.sheep.find(
		sheep => sheep.number > flea.from.number && Math.hypot(sheep.x - flea.x, sheep.y - flea.y) <= sheep.radius + FLEA_REACH,
	);
	if (reached) return land(game, reached);
	const hasGone = Math.abs(flea.x) > FARTHEST_SIDE || Math.abs(flea.y - flea.from.y) > FARTHEST_JUMP;
	if (!hasGone) return null;
	game.isOver = true;
	return { type: 'missed' };
}
