// Whether an answer is true is not known until the ships are revealed. But the
// four ships take 12 of the 64 cells, so nobody can say "water" for ever and
// never lose.
const SHIP_CELLS = 12;
const WATER_CELLS = 52;

export function validate(op, ctx) {
	const shot = ctx.get(op.payload.after);
	if (shot.type !== 'shoot') return false;
	const beforeShot = ctx.get(shot.payload.after);
	// What the shooter had joined or answered: a match or a shot of the other's.
	const isTheirsToAnswer = ctx.get(beforeShot.payload.after).author === op.author;

	const answered = { water: 0, hit: 0, sunk: 0 };
	answered[op.payload.result]++;
	for (let step = beforeShot; step.type !== 'join'; step = ctx.get(step.payload.after)) {
		if (step.type === 'answer' && step.author === op.author) answered[step.payload.result]++;
	}
	const hits = answered.hit + answered.sunk;
	const isFleetGone = answered.sunk === 4;
	return isTheirsToAnswer && answered.water <= WATER_CELLS && hits <= SHIP_CELLS && isFleetGone === (hits === SHIP_CELLS);
}
