// How the game looks: a night to count sheep in. It has its own colours, the
// same in light and in dark, and nothing here changes what happens in the game.
const SCENE_WIDTH = 360;
const TURN = 2 * Math.PI;

const isStill = matchMedia('(prefers-reduced-motion: reduce)');

const between = (from, to) => from + Math.random() * (to - from);

const STARS = Array.from({ length: 70 }, (_, index) => ({
	x: Math.random(),
	y: Math.random(),
	size: between(0.6, 1.8),
	// Those further away move less as the flea goes up.
	depth: 0.04 + 0.12 * (index / 70),
}));

/** What is only seen: where the camera is, what flies about and what still shakes. */
export const newScene = () => ({ seconds: 0, cameraY: 0, shake: 0, trail: [], tufts: [], words: [], bump: null });

function throwTufts(scene, { x, y }, count, color) {
	for (let tuft = 0; tuft < count; tuft++) {
		const angle = Math.random() * TURN;
		const speed = between(40, 190);
		scene.tufts.push({ x, y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed, size: between(2, 6), age: 0, color });
	}
}

const praiseFor = ({ sheep, passed, isCentred }) =>
	sheep.isBlack ? 'Ovella negra!' : passed > 1 ? (passed === 2 ? 'Dues de cop!' : `${passed} de cop!`) : isCentred ? 'Al mig!' : '';

/** Shows what a step of the game says that happened. */
export function celebrate(scene, { flea }, event) {
	if (event.type === 'landed') {
		const { sheep, gained, isCentred } = event;
		throwTufts(scene, flea, isCentred ? 18 : 8, sheep.isBlack ? BLACK.wool : WHITE.wool);
		if (isCentred) throwTufts(scene, flea, 10, '#ffd43b');
		scene.words.push({ text: `+${gained}`, praise: praiseFor(event), x: sheep.x, y: sheep.y - sheep.radius - 18, age: 0 });
		scene.bump = { sheep, x: Math.cos(flea.angle), y: Math.sin(flea.angle), age: 0 };
	}
	if (event.type === 'woke') {
		throwTufts(scene, flea, 26, event.sheep.isBlack ? BLACK.wool : WHITE.wool);
		scene.words.push({ text: 'Beee!', praise: '', x: event.sheep.x, y: event.sheep.y - event.sheep.radius - 18, age: 0 });
		scene.shake = 1;
	}
}

const stillYoung = lifetime => one => one.age < lifetime;

export function animate(scene, { flea }, seconds) {
	scene.seconds += seconds;
	scene.shake = Math.max(0, scene.shake - seconds * 2.5);
	// The same path however many frames a second there are.
	scene.cameraY += ((flea.sheep ?? flea.from).y - scene.cameraY) * (1 - Math.exp(-6 * seconds));
	for (const moving of [...scene.tufts, ...scene.words, ...scene.trail]) moving.age += seconds;
	if (scene.bump) scene.bump.age += seconds;
	for (const tuft of scene.tufts) {
		tuft.x += tuft.vx * seconds;
		tuft.y += tuft.vy * seconds;
		tuft.vy += 260 * seconds;
	}
	if (!flea.sheep) scene.trail.push({ x: flea.x, y: flea.y, age: 0 });
	scene.tufts = scene.tufts.filter(stillYoung(0.8));
	scene.words = scene.words.filter(stillYoung(1));
	scene.trail = scene.trail.filter(stillYoung(0.25));
}

// ---- Drawing ----

const WHITE = { wool: '#fff6ea', shade: '#e3d3e6', face: '#3b2f4a', eye: '#ffffff' };
const BLACK = { wool: '#4a3f63', shade: '#8f7fb8', face: '#f1d5c0', eye: '#2b2138' };

function disc(pen, x, y, radius, color) {
	pen.fillStyle = color;
	pen.beginPath();
	pen.arc(x, y, radius, 0, TURN);
	pen.fill();
}

function oval(pen, x, y, radiusX, radiusY, tilt, color) {
	pen.fillStyle = color;
	pen.beginPath();
	pen.ellipse(x, y, radiusX, radiusY, tilt, 0, TURN);
	pen.fill();
}

function drawSky(pen, scene, width, height, scale) {
	// The night changes colour as she goes up.
	const hue = 250 - scene.cameraY / 110;
	const sky = pen.createLinearGradient(0, 0, 0, height);
	sky.addColorStop(0, `hsl(${hue} 48% 15%)`);
	sky.addColorStop(1, `hsl(${hue + 40} 42% 34%)`);
	pen.fillStyle = sky;
	pen.fillRect(0, 0, width, height);
	for (const { x, y, size, depth } of STARS) {
		const down = (y * height - scene.cameraY * depth * scale) % height;
		pen.globalAlpha = 0.45 + 0.4 * Math.sin(scene.seconds * 1.5 + x * 40);
		disc(pen, x * width, down, size * scale, '#ffffff');
	}
	pen.globalAlpha = 1;
}

const WOOL_CURLS = 11;

function drawEye(pen, x, y, size, openness, colors) {
	if (openness > 0) {
		oval(pen, x, y, size, size * openness, 0, colors.eye);
		return disc(pen, x, y, size * 0.45 * openness, colors.face);
	}
	pen.beginPath();
	pen.arc(x, y - size * 0.4, size, 0.15 * Math.PI, 0.85 * Math.PI);
	pen.stroke();
}

function drawSheep(pen, scene, sheep) {
	const { radius, wakefulness } = sheep;
	const colors = sheep.isBlack ? BLACK : WHITE;
	const isStirring = wakefulness > 0.65;
	const tremble = isStirring ? Math.sin(scene.seconds * 70) * 2.5 * wakefulness : 0;
	const bounce = scene.bump?.sheep === sheep ? 11 * Math.exp(-6 * scene.bump.age) * Math.cos(20 * scene.bump.age) : 0;
	pen.save();
	pen.translate(sheep.x + tremble - (scene.bump?.x ?? 0) * bounce, sheep.y - (scene.bump?.y ?? 0) * bounce);
	const breath = 1 + 0.015 * Math.sin(scene.seconds * 2 + sheep.number);
	pen.scale(breath, breath);

	const curl = (color, reach, size) => {
		for (let at = 0; at < WOOL_CURLS; at++) {
			const angle = (at / WOOL_CURLS) * TURN;
			disc(pen, Math.cos(angle) * reach, Math.sin(angle) * reach, size, color);
		}
	};
	curl(colors.shade, radius * 0.76, radius * 0.26);
	curl(colors.wool, radius * 0.73, radius * 0.245);
	disc(pen, 0, 0, radius * 0.78, colors.wool);

	const faceY = radius * 0.12;
	for (const side of [-1, 1]) oval(pen, side * radius * 0.46, faceY - radius * 0.12, radius * 0.2, radius * 0.1, side * 0.45, colors.face);
	oval(pen, 0, faceY, radius * 0.36, radius * 0.43, 0, colors.face);
	for (const at of [-0.2, 0, 0.2]) disc(pen, at * radius, faceY - radius * 0.38, radius * 0.16, colors.wool);
	pen.strokeStyle = colors.eye;
	pen.lineWidth = radius * 0.045;
	pen.lineCap = 'round';
	// She opens one eye first, and both when it is almost too late.
	drawEye(pen, -radius * 0.15, faceY, radius * 0.1, wakefulness > 0.35 ? 1 : 0, colors);
	drawEye(pen, radius * 0.15, faceY, radius * 0.1, isStirring ? 1 : 0, colors);
	if (isStirring) disc(pen, 0, faceY + radius * 0.24, radius * 0.07, colors.eye);
	pen.restore();
}

function drawSnores(pen, scene, sheep) {
	pen.fillStyle = '#ffffff';
	for (const delay of [0, 0.5]) {
		const way = (scene.seconds * 0.4 + delay + sheep.number * 0.3) % 1;
		pen.globalAlpha = 0.7 * Math.sin(way * Math.PI);
		pen.font = `700 ${10 + way * 8}px system-ui`;
		pen.fillText('z', sheep.x + sheep.radius * 0.7 + way * 16, sheep.y - sheep.radius * 0.8 - way * 26);
	}
	pen.globalAlpha = 1;
}

/** Where she would go, shown for less and less as the person learns. */
function drawAim(pen, { flea }) {
	const dots = Math.max(3, 9 - Math.floor(flea.sheep.number / 3));
	for (let dot = 1; dot <= dots; dot++) {
		const away = flea.sheep.radius + 14 + dot * 14;
		pen.globalAlpha = 0.9 * (1 - dot / (dots + 1));
		disc(pen, flea.sheep.x + Math.cos(flea.angle) * away, flea.sheep.y + Math.sin(flea.angle) * away, 2.6, '#ffffff');
	}
	pen.globalAlpha = 1;
}

function drawFlea(pen, scene, { flea, isOver }) {
	const isRunning = Boolean(flea.sheep);
	const heading = isRunning ? flea.angle : isOver ? scene.seconds * 14 : Math.atan2(flea.vy, flea.vx);
	pen.save();
	pen.translate(flea.x, flea.y);
	pen.rotate(heading + Math.PI / 2);
	pen.scale(flea.sheep?.runSpeed < 0 ? -1 : 1, 1);
	if (!isRunning && !isOver) pen.scale(0.85, 1.25);
	pen.strokeStyle = '#8f2415';
	pen.lineWidth = 2.4;
	pen.lineCap = 'round';
	for (const [leg, x] of [-6, -1, 4].entries()) {
		const stride = isRunning ? Math.sin(scene.seconds * 28 + leg * 2) * 3.5 : -3;
		pen.beginPath();
		pen.moveTo(x, -7);
		pen.lineTo(x + stride, 1);
		pen.stroke();
	}
	oval(pen, -1, -11, 11, 8.5, -0.15, '#ff6b4a');
	oval(pen, -4, -13, 5, 3, -0.4, '#ff9d80');
	disc(pen, 6, -14, 4.6, '#ffffff');
	disc(pen, 7.4, -14, 2.2, '#2b2138');
	pen.restore();
}

function drawWords(pen, { words }) {
	pen.textAlign = 'center';
	for (const { text, praise, x, y, age } of words) {
		pen.globalAlpha = Math.min(1, 3 * (1 - age));
		// It comes in larger than it stays.
		const size = 30 * (1 + 0.6 * Math.exp(-14 * age));
		pen.fillStyle = '#ffd43b';
		pen.font = `800 ${size}px system-ui`;
		pen.fillText(text, x, y - 34 * age);
		pen.font = '700 15px system-ui';
		pen.fillText(praise, x, y - 34 * age - 30);
	}
	pen.globalAlpha = 1;
}

/**
 * Draws the scene as large as the canvas is on the page, with at least `height`
 * of it in sight, whichever way the phone is held.
 */
export function paint(canvas, scene, game, { height = 560, sheepAt = 0.68 } = {}) {
	const { clientWidth, clientHeight } = canvas;
	const [wide, tall] = [clientWidth, clientHeight].map(length => Math.round(length * devicePixelRatio));
	if (canvas.width !== wide) canvas.width = wide;
	if (canvas.height !== tall) canvas.height = tall;
	const pen = canvas.getContext('2d');
	const scale = Math.min(wide / SCENE_WIDTH, tall / height);
	pen.setTransform(1, 0, 0, 1, 0, 0);
	drawSky(pen, scene, wide, tall, scale);

	const shake = isStill.matches ? 0 : 9 * scene.shake;
	pen.setTransform(scale, 0, 0, scale, wide / 2, tall * sheepAt);
	pen.translate(Math.sin(scene.seconds * 61) * shake, Math.cos(scene.seconds * 53) * shake - scene.cameraY);
	const { flea } = game;
	for (const sheep of game.sheep) {
		drawSheep(pen, scene, sheep);
		if (sheep.number > (flea.sheep ?? flea.from).number) drawSnores(pen, scene, sheep);
	}
	if (flea.sheep) drawAim(pen, game);
	for (const { x, y, age } of scene.trail) {
		pen.globalAlpha = 0.5 * (1 - age / 0.25);
		disc(pen, x, y, 9 * (1 - age / 0.25), '#ff9d80');
	}
	for (const { x, y, size, age, color } of scene.tufts) {
		pen.globalAlpha = 1 - age / 0.8;
		disc(pen, x, y, size, color);
	}
	pen.globalAlpha = 1;
	drawFlea(pen, scene, game);
	drawWords(pen, scene);
}

/** The picture of the first page, always the same: the flea in the middle of a jump. */
export function paintCover(canvas) {
	const sheep = [
		{ number: 0, x: -118, y: 12, radius: 46 },
		{ number: 1, x: 4, y: -18, radius: 42, isBlack: true },
		{ number: 2, x: 122, y: 8, radius: 44 },
	].map(one => ({ isBlack: false, wakefulness: 0, ...one }));
	paint(canvas, newScene(), { sheep, flea: { from: sheep[0], sheep: null, x: -58, y: -62, vx: 1, vy: -0.4 }, isOver: false }, { height: 190, sheepAt: 0.62 });
}
