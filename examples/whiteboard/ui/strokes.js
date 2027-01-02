// The shape of a stroke. A point is `[x, y]`, or `[x, y, pressure]` from a pen
// that tells it, from 0 to 100, in whole units of the board: ten of them are a
// pixel at the zoom a board opens with.
export const COLORS = { ink: 'Tinta', grey: 'Gris', red: 'Vermell', orange: 'Taronja', green: 'Verd', blue: 'Blau', purple: 'Lila', pink: 'Rosa' };
export const WIDTHS = { 30: 'Fi', 70: 'Mitjà', 160: 'Gruixut' };

export const distanceBetween = ([x, y], [otherX, otherY]) => Math.hypot(otherX - x, otherY - y);

function distanceToSegment([x, y], [fromX, fromY], [toX, toY]) {
	const [acrossX, acrossY] = [toX - fromX, toY - fromY];
	const lengthSquared = acrossX ** 2 + acrossY ** 2 || 1;
	const along = Math.min(1, Math.max(0, ((x - fromX) * acrossX + (y - fromY) * acrossY) / lengthSquared));
	return Math.hypot(x - fromX - along * acrossX, y - fromY - along * acrossY);
}

/** Without the points that tell less than `tolerance` of its shape. */
export function simplified(points, tolerance) {
	if (points.length < 3) return points;
	const [first, last] = [points[0], points.at(-1)];
	let split = 0;
	let farthest = tolerance;
	points.forEach((point, index) => {
		const distance = distanceToSegment(point, first, last);
		if (distance > farthest) [split, farthest] = [index, distance];
	});
	// A curve through points too far from each other bulges where it turns.
	if (split === 0 && distanceBetween(first, last) > 40 * tolerance) split = points.length >> 1;
	if (split === 0) return [first, last];
	return [...simplified(points.slice(0, split + 1), tolerance), ...simplified(points.slice(split), tolerance).slice(1)];
}

function directionAt(points, index) {
	const [before, after] = [points[Math.max(0, index - 1)], points[Math.min(points.length - 1, index + 1)]];
	const length = distanceBetween(before, after) || 1;
	return [(after[0] - before[0]) / length, (after[1] - before[1]) / length];
}

// From each point to the next, turning at none, as SVG says it.
function curvesThrough(points) {
	return points.slice(1).map((to, index) => {
		const from = points[index];
		const third = distanceBetween(from, to) / 3;
		const [leaving, arriving] = [directionAt(points, index), directionAt(points, index + 1)];
		const controls = [from[0] + leaving[0] * third, from[1] + leaving[1] * third, to[0] - arriving[0] * third, to[1] - arriving[1] * third];
		return `C${[...controls.map(Math.round), to[0], to[1]].join(' ')}`;
	});
}

const startAt = ([x, y]) => `M${x} ${y}`;

const linesByPoints = new WeakMap();

/** A stroke as the lines that draw it, `{ path, width }`: one, or many when the pressure changes its width. */
export function linesOf({ points, width }) {
	if (!linesByPoints.has(points)) linesByPoints.set(points, workOutLines(points, width));
	return linesByPoints.get(points);
}

function workOutLines(points, width) {
	const widthAt = ([, , pressure = 50]) => width * (0.4 + (1.2 * pressure) / 100);
	// A line to where it is already would not be drawn.
	if (points.length === 1) return [{ path: `${startAt(points[0])}l1 0`, width: widthAt(points[0]) }];
	const curves = curvesThrough(points);
	if (points[0].length === 2) return [{ path: startAt(points[0]) + curves.join(''), width }];
	return curves.map((curve, index) => ({ path: startAt(points[index]) + curve, width: widthAt(points[index + 1]) }));
}

export const touches = ({ points, width }, point, reach) =>
	points.some((to, index) => distanceToSegment(point, points[Math.max(0, index - 1)], to) <= reach + width / 2);

/** The least rectangle that has them all, or `null` without any. */
export function boundsOf(strokes) {
	if (strokes.length === 0) return null;
	let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
	for (const { points, width } of strokes) {
		for (const [x, y] of points) {
			left = Math.min(left, x - width);
			top = Math.min(top, y - width);
			right = Math.max(right, x + width);
			bottom = Math.max(bottom, y + width);
		}
	}
	return { left, top, width: right - left, height: bottom - top };
}
