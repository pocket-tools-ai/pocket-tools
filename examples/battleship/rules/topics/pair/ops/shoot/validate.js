// Whoever joins shoots first, and from then on whoever has just answered.
// Nobody shoots twice at a cell, nor once their own four ships are sunk.
export function validate(op, ctx) {
	const previous = ctx.get(op.payload.after);
	if (!['join', 'answer'].includes(previous.type) || previous.author !== op.author) return false;

	let sunkShips = 0;
	for (let step = previous; step.type !== 'join'; step = ctx.get(step.payload.after)) {
		if (step.author !== op.author) continue;
		if (step.type === 'shoot' && step.payload.cell === op.payload.cell) return false;
		if (step.payload.result === 'sunk') sunkShips++;
	}
	return sunkShips < 4;
}
