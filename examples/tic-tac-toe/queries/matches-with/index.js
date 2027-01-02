export function query({ other }, ctx) {
	const me = ctx.me();
	const topic = ctx.topic('pair', [me, other].sort().join('-'));
	return { topic, matches: matchesOfPair(ctx.operationsInOrder(topic), [me, other], 'move', isOver).map(standingOf) };
}

const LINES = [
	[0, 1, 2], [3, 4, 5], [6, 7, 8],
	[0, 3, 6], [1, 4, 7], [2, 5, 8],
	[0, 4, 8], [2, 4, 6],
];

const lineOf = board => LINES.find(([a, b, c]) => board[a] !== null && board[a] === board[b] && board[a] === board[c]) ?? null;

/** `board` has 0 for who started, 1 for the other. */
function boardAfter(moves) {
	const board = Array(9).fill(null);
	moves.forEach((move, at) => (board[move.payload.cell] = at % 2));
	return board;
}

const isOver = moves => moves.length === 9 || lineOf(boardAfter(moves)) !== null;

function standingOf({ starter, opponent, start, steps }) {
	const players = [starter, opponent];
	const board = boardAfter(steps);
	const line = lineOf(board);
	const last = steps.at(-1) ?? start;
	return {
		board,
		line,
		id: start.hash,
		last: { hash: last.hash, timestamp: last.timestamp },
		lastCell: steps.at(-1)?.payload.cell ?? null,
		winner: line && players[board[line[0]]],
		over: isOver(steps),
		next: players[steps.length % 2],
	};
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
