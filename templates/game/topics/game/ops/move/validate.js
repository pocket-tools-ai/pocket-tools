// `after` is the move before this one, or the join for the first move. Walking
// back from it rebuilds the board, so the rule can check whose turn it is, that
// the cell is free and that nobody has won yet. Rules cannot import, so the
// lines are written out here as well as in app.js.
const LINES = [
	[0, 1, 2], [3, 4, 5], [6, 7, 8],
	[0, 3, 6], [1, 4, 7], [2, 5, 8],
	[0, 4, 8], [2, 4, 6],
];

export function validate(op, ctx) {
	const earlier = [];
	let step = ctx.get(op.payload.after);
	while (step !== null && step.type === 'move') {
		earlier.unshift(step);
		step = ctx.get(step.payload.after);
	}
	if (step === null || step.type !== 'join') return false;
	const start = ctx.get(step.payload.start);
	if (start === null) return false;

	const players = [start.author, step.author];
	const board = Array(9).fill(null);
	earlier.forEach((move, index) => (board[move.payload.cell] = index % 2));
	const won = LINES.some(([a, b, c]) => board[a] !== null && board[a] === board[b] && board[a] === board[c]);
	return !won && players[earlier.length % 2] === op.author && board[op.payload.cell] === null;
}
