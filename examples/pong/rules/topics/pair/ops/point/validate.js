const GOAL = 5;

// The points of a match are a chain, back to its `start`.
export function validate(op, ctx) {
	const points = { host: 0, guest: 0 };
	let start = ctx.get(op.payload.after);
	while (start.type === 'point') {
		points[start.payload.to]++;
		start = ctx.get(start.payload.after);
	}
	return start.type === 'start' && start.author === op.author && Math.max(points.host, points.guest) < GOAL;
}
