export function query({ other }, ctx) {
	const me = ctx.me();
	const topic = ctx.topic('pair', [me, other].sort().join('-'));
	return { topic, matches: matchesOfPair(ctx.operationsInOrder(topic), [me, other], 'point', isOver).map(standingOf) };
}

const GOAL = 5;

function pointsAfter(steps) {
	const points = { host: 0, guest: 0 };
	for (const { payload } of steps) points[payload.to]++;
	return points;
}

const isOver = steps => Math.max(...Object.values(pointsAfter(steps))) >= GOAL;

function standingOf({ starter: host, opponent: guest, start, steps }) {
	const points = pointsAfter(steps);
	const over = isOver(steps);
	const last = steps.at(-1) ?? start;
	return { id: start.hash, host, guest, points, last: { hash: last.hash, timestamp: last.timestamp }, over, winner: over ? (points.host > points.guest ? host : guest) : null };
}

/**
 * What two people have played with each other, oldest first, from the
 * operations of their topic: `{ starter, opponent, start, steps }`, `steps` being
 * those of `stepType` (a move, a point) after the `start`. Anyone can write in the
 * topic, and what others write is left out. Each names the one before it in `after`, and a `start` the last step of the match before. Of two that
 * follow the same one, the first counts, and an author's log keeps its order,
 * so nobody takes one back. If both start at once, it is the match that went on.
 */
function matchesOfPair(ops, pair, stepType, isOver) {
	const startsAfter = new Map();
	const stepAfter = new Map();
	for (const op of ops.filter(({ author }) => pair.includes(author))) {
		const { after } = op.payload;
		if (op.type === 'start') startsAfter.set(after, [...(startsAfter.get(after) ?? []), op]);
		if (op.type === stepType && !stepAfter.has(after)) stepAfter.set(after, op);
	}

	const matches = [];
	let previousEnd;
	for (;;) {
		const starts = startsAfter.get(previousEnd) ?? [];
		const start = starts.find(({ hash }) => stepAfter.has(hash)) ?? starts[0];
		if (!start) return matches;
		const steps = [];
		for (let step = stepAfter.get(start.hash); step; step = stepAfter.get(step.hash)) steps.push(step);
		matches.push({ starter: start.author, opponent: pair.find(person => person !== start.author), start, steps });
		if (!isOver(steps)) return matches;
		previousEnd = steps.at(-1).hash;
	}
}
