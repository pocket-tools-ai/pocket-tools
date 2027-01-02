// `after` is the move before this one, or the `start` for the first. Walking
// back from it rebuilds the board, so the rule can check whose turn it is, that
// the cell is free and that nobody has won yet. The second player is whoever
// answers the first move: that it is one of the two, `matches.js` sees to. Rules cannot import, so the
// lines are written out here as well as in app.js.
const LINES = [
	[0, 1, 2], [3, 4, 5], [6, 7, 8],
	[0, 3, 6], [1, 4, 7], [2, 5, 8],
	[0, 4, 8], [2, 4, 6],
];

export function validate(op, ctx) {
	const earlier = [];
	let start = ctx.get(op.payload.after);
	while (start.type === 'move') {
		earlier.unshift(start);
		start = ctx.get(start.payload.after);
	}
	if (start.type !== 'start') return false;

	const [first, second] = [start.author, earlier[1]?.author];
	const isTheirTurn = earlier.length % 2 === 0 ? op.author === first : second ? op.author === second : op.author !== first;
	const board = Array(9).fill(null);
	earlier.forEach((move, index) => (board[move.payload.cell] = index % 2));
	const won = LINES.some(([a, b, c]) => board[a] !== null && board[a] === board[b] && board[a] === board[c]);
	return !won && isTheirTurn && board[op.payload.cell] === null;
}
