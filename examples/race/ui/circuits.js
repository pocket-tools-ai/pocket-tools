// A circuit is the closed curve through its `corners`, each `[x, z, height]` in metres.
// Everything on it is placed by how far along that curve it is, how far to the
// right of it, and how much to the right it points, so that whoever drives,
// a ghost and those seen from other phones follow the bends alike.
export const LAPS = 3;
export const ROAD_HALF_WIDTH = 6;
export const BARRIER_OFFSET = 10;

const METRES_BETWEEN_SAMPLES = 3;
const CURVE_STEPS_PER_CORNER = 60;

const CIRCUITS = [
	{
		id: 'valley',
		name: 'La vall',
		corners: [[-60, 0, 0], [0, 0, 0], [72, -4, 0], [128, 18, 3], [142, 70, 7], [106, 112, 9], [58, 98, 7], [24, 62, 4], [-18, 74, 4], [-36, 124, 7], [-86, 138, 9], [-132, 102, 6], [-138, 44, 3], [-112, 8, 1]],
		colors: { skyTop: '#2f80d8', skyLow: '#cfe9f7', sun: '#fff3d6', ground: '#6fae4a', groundHigh: '#8fbf5a', shoulder: '#7dbb55', mountains: '#6d8fa8', plants: '#2f7d4a', rocks: '#8c9499' },
		plant: 'pine',
	},
	{
		id: 'desert',
		name: 'El desert',
		corners: [[-90, 0, 2], [0, -6, 0], [90, 0, 0], [152, -22, 3], [198, 12, 7], [178, 62, 8], [116, 68, 5], [60, 54, 2], [14, 78, 3], [26, 128, 6], [-14, 164, 9], [-68, 142, 9], [-80, 88, 6], [-126, 64, 4], [-140, 22, 3]],
		colors: { skyTop: '#4b4e9e', skyLow: '#ffc58a', sun: '#ffd9a0', ground: '#d99a5b', groundHigh: '#c47a45', shoulder: '#e3ab6c', mountains: '#a8615c', plants: '#4f7f52', rocks: '#a95f3f' },
		plant: 'cactus',
	},
];

const between = (from, to, part) => from + (to - from) * part;

// Catmull-Rom: it goes through every corner, and leaves each as it came in.
function curveBetween(before, from, to, after, part) {
	return from.map((_, axis) => {
		const [a, b, c, d] = [before[axis], from[axis], to[axis], after[axis]];
		return b + 0.5 * part * (c - a + part * (2 * a - 5 * b + 4 * c - d + part * (3 * (b - c) + d - a)));
	});
}

function pointsOnCurve(corners) {
	const corner = index => corners[(index + corners.length) % corners.length];
	return corners.flatMap((_, index) =>
		Array.from({ length: CURVE_STEPS_PER_CORNER }, (_, step) =>
			curveBetween(corner(index - 1), corner(index), corner(index + 1), corner(index + 2), step / CURVE_STEPS_PER_CORNER)));
}

const flatDistance = (one, other) => Math.hypot(other[0] - one[0], other[1] - one[1]);

function evenlySpaced(points) {
	const lengths = points.map((point, index) => flatDistance(point, points[(index + 1) % points.length]));
	const length = lengths.reduce((total, one) => total + one, 0);
	const count = Math.round(length / METRES_BETWEEN_SAMPLES);
	const spacing = length / count;
	const samples = [];
	let walked = 0;
	points.forEach((point, index) => {
		const next = points[(index + 1) % points.length];
		while (samples.length < count && samples.length * spacing <= walked + lengths[index]) {
			const part = (samples.length * spacing - walked) / lengths[index];
			samples.push(point.map((value, axis) => between(value, next[axis], part)));
		}
		walked += lengths[index];
	});
	return { length, spacing, samples };
}

const shortestTurn = angle => Math.atan2(Math.sin(angle), Math.cos(angle));

function measured({ corners, ...circuit }) {
	const { length, spacing, samples } = evenlySpaced(pointsOnCurve(corners));
	const at = index => samples[(index + samples.length) % samples.length];
	const headings = samples.map((_, index) => Math.atan2(at(index + 1)[0] - at(index - 1)[0], at(index + 1)[1] - at(index - 1)[1]));
	const road = samples.map(([x, z, height], index) => ({
		x,
		z,
		height,
		heading: headings[index],
		turnToNext: shortestTurn(headings[(index + 1) % samples.length] - headings[index]),
	}));
	return { ...circuit, length, spacing, road };
}

export const circuits = CIRCUITS.map(measured);
export const circuitWithId = id => circuits.find(circuit => circuit.id === id);

function sampleBefore({ length, spacing, road }, distance) {
	const samplesAlong = (((distance % length) + length) % length) / spacing;
	const index = Math.floor(samplesAlong) % road.length;
	return { sample: road[index], next: road[(index + 1) % road.length], part: samplesAlong - Math.floor(samplesAlong) };
}

/** How sharply the road bends there, to the right if positive: 1 / the radius in metres. */
export const bendAt = (circuit, distance) => -sampleBefore(circuit, distance).sample.turnToNext / circuit.spacing;

/** Where that is in the world. `heading` is what three.js turns something by to face along the road. */
export function placeOnRoad(circuit, distance, offset = 0) {
	const { sample, next, part } = sampleBefore(circuit, distance);
	const heading = sample.heading + sample.turnToNext * part;
	return {
		x: between(sample.x, next.x, part) - Math.cos(heading) * offset,
		y: between(sample.height, next.height, part),
		z: between(sample.z, next.z, part) + Math.sin(heading) * offset,
		heading,
		slope: Math.atan((next.height - sample.height) / circuit.spacing),
	};
}

/** The circuit seen from above, as the path of an SVG with this `viewBox`. */
export function mapOf({ road }) {
	const margin = 18;
	const xs = road.map(({ x }) => -x);
	const zs = road.map(({ z }) => -z);
	const [left, top] = [Math.min(...xs) - margin, Math.min(...zs) - margin];
	return {
		viewBox: [left, top, Math.max(...xs) + margin - left, Math.max(...zs) + margin - top].map(Math.round).join(' '),
		path: `M${road.map((_, index) => `${xs[index].toFixed(1)} ${zs[index].toFixed(1)}`).join('L')}Z`,
	};
}
