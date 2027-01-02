// What a circuit and a car look like, as few meshes as can be: each kind of
// thing is one, in flat colours painted on its corners, with no pictures.
import { BARRIER_OFFSET, ROAD_HALF_WIDTH, placeOnRoad } from './circuits.js';
import {
	BackSide,
	BoxGeometry,
	BufferGeometry,
	Color,
	ConeGeometry,
	CylinderGeometry,
	Float32BufferAttribute,
	IcosahedronGeometry,
	InstancedMesh,
	Mesh,
	MeshBasicMaterial,
	MeshLambertMaterial,
	Object3D,
	SphereGeometry,
	mergeGeometries,
} from './lib/three/three.min.js';

export const VIEW_METRES = 650;

// The same circuit has the same trees each time, on every phone.
function randomFrom(seed) {
	let state = seed;
	return () => {
		state = (state * 1664525 + 1013904223) >>> 0;
		return state / 2 ** 32;
	};
}

export const flatPaint = () => new MeshLambertMaterial({ vertexColors: true, flatShading: true });

/** The geometry with every face of the color that `colorAt(x, y, z)` gives for its middle. */
function painted(geometry, colorAt) {
	const loose = geometry.index ? geometry.toNonIndexed() : geometry;
	const { array } = loose.getAttribute('position');
	const colors = new Float32Array(array.length);
	const color = new Color();
	for (let face = 0; face < array.length; face += 9) {
		const middle = [0, 1, 2].map(axis => (array[face + axis] + array[face + 3 + axis] + array[face + 6 + axis]) / 3);
		color.set(typeof colorAt === 'function' ? colorAt(...middle) : colorAt);
		for (let corner = 0; corner < 9; corner += 3) color.toArray(colors, face + corner);
	}
	const bare = new BufferGeometry();
	bare.setAttribute('position', loose.getAttribute('position'));
	bare.setAttribute('color', new Float32BufferAttribute(colors, 3));
	return bare;
}

const box = (width, height, depth, [x, y, z], color) => painted(new BoxGeometry(width, height, depth).translate(x, y, z), color);

// ---- The road ----

const LINE = '#f2f2ee';
const ASPHALT = '#4a4d57';

// Across the road, from the left to the right: `[offset, height]`, and the
// color of what is between each and the next, `stretch` being every few metres.
function acrossTheRoad({ shoulder, ground }) {
	const kerb = stretch => (stretch % 2 ? '#d8433b' : LINE);
	const barrier = stretch => (Math.floor(stretch / 2) % 2 ? '#e6e8ea' : '#c2413a');
	const [road, wall] = [ROAD_HALF_WIDTH, BARRIER_OFFSET];
	return [
		[-wall - 7, -4, ground],
		[-wall - 0.5, 0.9, barrier],
		[-wall, 0.9, barrier],
		[-wall, 0, shoulder],
		[-road - 0.9, 0, kerb],
		[-road, 0, LINE],
		[-road + 0.25, 0, ASPHALT],
		[-0.12, 0, stretch => (stretch % 4 < 2 ? LINE : ASPHALT)],
		[0.12, 0, ASPHALT],
		[road - 0.25, 0, LINE],
		[road, 0, kerb],
		[road + 0.9, 0, shoulder],
		[wall, 0, barrier],
		[wall, 0.9, barrier],
		[wall + 0.5, 0.9, ground],
		[wall + 7, -4, ground],
	];
}

function roadGeometry(circuit) {
	const across = acrossTheRoad(circuit.colors);
	const positions = [];
	const colors = [];
	const color = new Color();
	const rows = circuit.road.map((_, index) => {
		const distance = index * circuit.spacing;
		return across.map(([offset, height]) => {
			const { x, y, z } = placeOnRoad(circuit, distance, offset);
			return [x, y + height, z];
		});
	});
	rows.forEach((row, stretch) => {
		const nextRow = rows[(stretch + 1) % rows.length];
		for (let column = 0; column + 1 < across.length; column++) {
			positions.push(...row[column], ...row[column + 1], ...nextRow[column], ...row[column + 1], ...nextRow[column + 1], ...nextRow[column]);
			const paint = across[column][2];
			color.set(typeof paint === 'function' ? paint(stretch) : paint);
			for (let corner = 0; corner < 6; corner++) colors.push(color.r, color.g, color.b);
		}
	});
	const geometry = new BufferGeometry();
	geometry.setAttribute('position', new Float32BufferAttribute(positions, 3));
	geometry.setAttribute('color', new Float32BufferAttribute(colors, 3));
	return geometry;
}

function startGantry(circuit) {
	const { x, y, z, heading } = placeOnRoad(circuit, 0);
	const parts = [box(0.5, 6, 0.5, [-8, 3, 0], '#e6e8ea'), box(0.5, 6, 0.5, [8, 3, 0], '#e6e8ea')];
	const squares = 22;
	for (let column = 0; column < squares; column++) {
		for (let row = 0; row < 2; row++) {
			const color = (column + row) % 2 ? '#1c1d22' : '#ffffff';
			const across = (column - squares / 2 + 0.5) * (16 / squares);
			parts.push(box(16 / squares, 0.7, 0.4, [across, 5 + row * 0.7, 0], color));
			if (Math.abs(across) < ROAD_HALF_WIDTH) parts.push(box(16 / squares, 0.04, 0.7, [across, 0, (row - 0.5) * 0.7], color));
		}
	}
	return mergeGeometries(parts).rotateY(heading).translate(x, y, z);
}

// ---- The land ----

/** How far that is from the middle of the road, and how high the road is there. */
function nearestRoad({ road }, x, z) {
	let nearest = Infinity;
	let height = 0;
	let weights = 0;
	for (let index = 0; index < road.length; index += 2) {
		const squared = (road[index].x - x) ** 2 + (road[index].z - z) ** 2;
		nearest = Math.min(nearest, squared);
		const weight = 1 / (squared + 4) ** 2;
		height += road[index].height * weight;
		weights += weight;
	}
	return { metres: Math.sqrt(nearest), height: height / weights };
}

const smoothly = part => {
	const inside = Math.min(1, Math.max(0, part));
	return inside * inside * (3 - 2 * inside);
};

function landHeightAt(circuit, x, z) {
	const { metres, height } = nearestRoad(circuit, x, z);
	const hills = 7 + 6 * Math.sin(x / 41 + 1) * Math.cos(z / 37) + 4 * Math.sin((x + z) / 23);
	return height - 1.2 + hills * smoothly((metres - 20) / 60);
}

function middleOf({ road }) {
	const halfway = axis => (Math.min(...road.map(sample => sample[axis])) + Math.max(...road.map(sample => sample[axis]))) / 2;
	return { x: halfway('x'), z: halfway('z') };
}

function landGeometry(circuit, random) {
	const { x: middleX, z: middleZ } = middleOf(circuit);
	const { ground, groundHigh } = circuit.colors;
	const cell = 11;
	const across = 60;
	const heights = new Map();
	const corner = (column, row) => {
		const x = middleX + (column - across / 2) * cell;
		const z = middleZ + (row - across / 2) * cell;
		const key = column * 1000 + row;
		if (!heights.has(key)) heights.set(key, landHeightAt(circuit, x, z));
		return [x, heights.get(key), z];
	};
	const positions = [];
	for (let column = 0; column < across; column++) {
		for (let row = 0; row < across; row++) {
			const [a, b, c, d] = [corner(column, row), corner(column, row + 1), corner(column + 1, row), corner(column + 1, row + 1)];
			positions.push(...a, ...b, ...c, ...b, ...d, ...c);
		}
	}
	const geometry = new BufferGeometry();
	geometry.setAttribute('position', new Float32BufferAttribute(positions, 3));
	const [low, high, color] = [new Color(ground), new Color(groundHigh), new Color()];
	return painted(geometry, (_x, y) => color.lerpColors(low, high, smoothly(y / 18) * 0.8 + random() * 0.2));
}

// ---- What grows on it ----

const pillar = (width, height, place, color) => box(width, height, width, place, color);

const PLANTS = {
	pine: color => [
		painted(new CylinderGeometry(0.35, 0.5, 2, 5).translate(0, 1, 0), '#7a5638'),
		painted(new ConeGeometry(2.6, 4.5, 6).translate(0, 4, 0), color),
		painted(new ConeGeometry(1.9, 3.8, 6).translate(0, 6.4, 0), color),
	],
	cactus: color => [
		pillar(0.9, 5, [0, 2.5, 0], color),
		pillar(0.7, 0.7, [1, 2.2, 0], color),
		pillar(0.7, 2.2, [1.6, 3, 0], color),
		pillar(0.7, 0.7, [-1, 3, 0], color),
		pillar(0.7, 1.7, [-1.6, 3.5, 0], color),
	],
};

function scattered(circuit, geometry, count, { from, to, smallest, largest }, random) {
	const mesh = new InstancedMesh(geometry, flatPaint(), count);
	const { x: middleX, z: middleZ } = middleOf(circuit);
	const [spot, shade] = [new Object3D(), new Color()];
	for (let placed = 0; placed < count; ) {
		const [x, z] = [middleX + (random() - 0.5) * 520, middleZ + (random() - 0.5) * 420];
		const { metres } = nearestRoad(circuit, x, z);
		if (metres < from || metres > to) continue;
		spot.position.set(x, landHeightAt(circuit, x, z) - 0.3, z);
		spot.rotation.y = random() * Math.PI * 2;
		spot.scale.setScalar(smallest + random() * (largest - smallest));
		spot.updateMatrix();
		mesh.setMatrixAt(placed, spot.matrix);
		mesh.setColorAt(placed, shade.setScalar(0.8 + random() * 0.35));
		placed++;
	}
	return mesh;
}

// ---- What is far ----

function mountains(circuit, random) {
	const { x: middleX, z: middleZ } = middleOf(circuit);
	const cones = Array.from({ length: 30 }, (_, index) => {
		const around = (index / 30) * Math.PI * 2;
		const height = 45 + random() * 65;
		return new ConeGeometry(50 + random() * 40, height, 5)
			.rotateY(random() * 6)
			.translate(middleX + Math.sin(around) * 380, height / 2 - 12, middleZ + Math.cos(around) * 380);
	});
	return new Mesh(painted(mergeGeometries(cones), circuit.colors.mountains), flatPaint());
}

function clouds(circuit, random) {
	const puffs = Array.from({ length: 12 }, (_, index) => {
		const around = (index / 12) * Math.PI * 2 + random();
		const [x, y, z] = [Math.sin(around) * 420, 130 + random() * 70, Math.cos(around) * 420];
		return [-1, 0, 1].map(side => new IcosahedronGeometry(side === 0 ? 20 : 14, 0).scale(1.5, 0.5, 1).rotateY(around).translate(x + side * 20 * Math.cos(around), y, z - side * 20 * Math.sin(around)));
	}).flat();
	// No light on them, or the ground's would paint them from below.
	const [white, low, color] = [new Color('#ffffff'), new Color(circuit.colors.skyLow), new Color()];
	const shaded = painted(mergeGeometries(puffs), () => color.lerpColors(white, low, random() * 0.5));
	return new Mesh(shaded, new MeshBasicMaterial({ vertexColors: true, fog: false }));
}

function sky({ colors }) {
	const [low, high, color] = [new Color(colors.skyLow), new Color(colors.skyTop), new Color()];
	const geometry = new SphereGeometry(VIEW_METRES * 0.95, 16, 24);
	const { array } = geometry.getAttribute('position');
	const shades = [];
	for (let corner = 0; corner < array.length; corner += 3) shades.push(...color.lerpColors(low, high, smoothly(array[corner + 1] / 380)).toArray());
	geometry.setAttribute('color', new Float32BufferAttribute(shades, 3));
	const mesh = new Mesh(geometry, new MeshBasicMaterial({ vertexColors: true, side: BackSide, fog: false, depthWrite: false }));
	// Drawn first, and wherever the camera is, it is in the middle.
	mesh.renderOrder = -1;
	mesh.name = 'sky';
	return mesh;
}

/** Everything that does not move. */
export function landscapeOf(circuit) {
	const random = randomFrom(circuit.id.length * 7919);
	const { plants, rocks } = circuit.colors;
	return [
		sky(circuit),
		mountains(circuit, random),
		clouds(circuit, random),
		new Mesh(landGeometry(circuit, random), flatPaint()),
		new Mesh(mergeGeometries([roadGeometry(circuit), startGantry(circuit)]), flatPaint()),
		scattered(circuit, mergeGeometries(PLANTS[circuit.plant](plants)), 190, { from: 17, to: 110, smallest: 0.7, largest: 1.6 }, random),
		scattered(circuit, painted(new IcosahedronGeometry(1.4, 0), rocks), 70, { from: 15, to: 80, smallest: 0.5, largest: 2.2 }, random),
	];
}

// ---- A car ----

const RUBBER = '#22242a';
const GLASS = '#2b3a4a';

/** A box whose top is smaller than its bottom, by as much of its width and its length. */
function tapered(width, height, depth, place, [narrower, shorter], color) {
	const geometry = new BoxGeometry(width, height, depth);
	const position = geometry.getAttribute('position');
	for (let corner = 0; corner < position.count; corner++) {
		if (position.getY(corner) < 0) continue;
		position.setX(corner, position.getX(corner) * narrower);
		position.setZ(corner, position.getZ(corner) * shorter);
	}
	return painted(geometry.translate(...place), color);
}

const wheel = (x, z) => [
	painted(new CylinderGeometry(0.42, 0.42, 0.42, 10).rotateZ(Math.PI / 2).translate(x, 0.42, z), RUBBER),
	painted(new CylinderGeometry(0.2, 0.2, 0.44, 6).rotateZ(Math.PI / 2).translate(x, 0.42, z), '#c9cdd3'),
];

/** It faces +z. */
export const carBodyGeometry = color =>
	mergeGeometries([
		tapered(1.9, 0.5, 4, [0, 0.6, 0], [0.92, 0.94], color),
		tapered(1.6, 0.52, 1.9, [0, 1.1, -0.25], [0.76, 0.62], GLASS),
		box(1.15, 0.06, 1.05, [0, 1.38, -0.25], color),
		box(0.3, 0.02, 1.2, [0, 0.86, 1.3], '#f4f4f4'),
		box(1.8, 0.08, 0.45, [0, 1.25, -1.85], color),
		box(0.1, 0.4, 0.3, [-0.7, 1.03, -1.85], RUBBER),
		box(0.1, 0.4, 0.3, [0.7, 1.03, -1.85], RUBBER),
		box(0.4, 0.16, 0.1, [-0.65, 0.66, -1.99], '#ff4a3d'),
		box(0.4, 0.16, 0.1, [0.65, 0.66, -1.99], '#ff4a3d'),
		box(0.4, 0.16, 0.1, [-0.62, 0.62, 1.99], '#fff4c4'),
		box(0.4, 0.16, 0.1, [0.62, 0.62, 1.99], '#fff4c4'),
		...wheel(-0.9, -1.25),
		...wheel(0.9, -1.25),
	]);

export const frontWheelGeometry = () => mergeGeometries(wheel(0, 0));
export const FRONT_WHEELS = [[-0.9, 0, 1.25], [0.9, 0, 1.25]];
