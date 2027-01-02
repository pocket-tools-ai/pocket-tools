const MS_BETWEEN_POINTS = 250;
// 60 metres a second, which no car reaches.
const MOST_CENTIMETRES_BETWEEN_POINTS = 1500;

// The path has a point for every quarter of a second of the lap, each with how
// far along it is, and goes forward no faster than a car can.
export function validate(op) {
	const { time, path } = op.payload;
	if (path.length !== 3 * (Math.floor(time / MS_BETWEEN_POINTS) + 1)) return false;
	for (let point = 3; point < path.length; point += 3) {
		const forward = path[point] - path[point - 3];
		if (forward < 0 || forward > MOST_CENTIMETRES_BETWEEN_POINTS) return false;
	}
	return true;
}
