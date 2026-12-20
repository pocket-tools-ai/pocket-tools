import { createOperation, me, offerApp, readOnly, topic } from './__api.js';
import { ops } from './lib/logs.js';
import { reactive, signal } from './lib/signalium.js';
import { drawWhenChanged, el } from './lib/ui.js';

const manifest = await (await fetch('manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;
// Opened from its link on the web, where only looking is possible: the
// bar along the bottom says so, and tapping it offers the app.
const readOnlyBar = document.getElementById('read-only');
readOnlyBar.hidden = !readOnly;
readOnlyBar.addEventListener('click', offerApp);

const myId = await me();
const lobby = await topic('lobby');
const lobbyOps = ops(lobby);
// The lobby shows once its operations are in, not empty before.
lobbyOps.loaded.then(() => document.body.classList.remove('loading'));

// ---- Names, from the lobby ----

// The app keeps no names: each person sets theirs, and the latest one counts.
const names = reactive(() => {
	const byAuthor = new Map();
	for (const op of lobbyOps()) {
		if (op.type === 'set-name') byAuthor.set(op.author, op.payload.name.trim());
	}
	return byAuthor;
});

function nameOf(author, nameMap) {
	if (author === myId) return 'tu';
	return nameMap.get(author) ?? 'algú';
}

// ---- Games: each in its own topic, announced in the lobby ----

// The lobby only has each game's key. Every game's moves live in
// topic('game', key), so its rules can check them against the rest of that
// game, and the lobby follows each topic to show how the game stands.
const followed = signal(new Map());
const following = new Set();

async function follow(key) {
	if (following.has(key)) return;
	following.add(key);
	const topicId = await topic('game', key);
	followed.value = new Map(followed.value).set(key, { topicId, ops: ops(topicId) });
}

const announced = reactive(() => {
	const byKey = new Map();
	for (const op of lobbyOps()) {
		if (op.type === 'announce' && !byKey.has(op.payload.key)) byKey.set(op.payload.key, op);
	}
	return [...byKey.values()];
});

drawWhenChanged(
	() => announced(),
	list => list.forEach(op => follow(op.payload.key)),
);

const LINES = [
	[0, 1, 2], [3, 4, 5], [6, 7, 8],
	[0, 3, 6], [1, 4, 7], [2, 5, 8],
	[0, 4, 8], [2, 4, 6],
];

/**
 * How a game stands, from its topic's operations. The rules let anyone write
 * a second start or join, and moves after them: the game is the first start,
 * the first join to it, and the chain of moves that follows that join, each
 * the first one written after the last.
 */
function play(gameOps) {
	const start = gameOps.find(op => op.type === 'start');
	if (!start) return null;
	const join = gameOps.find(op => op.type === 'join' && op.payload.start === start.hash);
	const players = [start.author, join?.author ?? null];
	const board = Array(9).fill(null);
	let last = join;
	let moves = 0;
	let lastCell = null;
	while (last) {
		const next = gameOps.find(op => op.type === 'move' && op.payload.after === last.hash);
		if (!next) break;
		board[next.payload.cell] = moves % 2;
		lastCell = next.payload.cell;
		last = next;
		moves++;
	}
	const line = LINES.find(([a, b, c]) => board[a] !== null && board[a] === board[b] && board[a] === board[c]) ?? null;
	return {
		start,
		players,
		board,
		last,
		lastCell,
		line,
		winner: line ? board[line[0]] : null,
		draw: !line && moves === 9,
		turn: moves % 2,
	};
}

const games = reactive(() =>
	announced()
		.map(op => {
			const game = followed.value.get(op.payload.key);
			return { key: op.payload.key, topicId: game?.topicId, timestamp: op.timestamp, state: game ? play(game.ops()) : null };
		})
		.filter(game => game.state !== null)
		.sort((a, b) => b.timestamp - a.timestamp),
);

// ---- Writing ----

const toast = document.getElementById('toast');
function showToast(text) {
	toast.textContent = text;
	toast.hidden = false;
	clearTimeout(showToast.timer);
	showToast.timer = setTimeout(() => (toast.hidden = true), 2000);
}

// The screen changes when the operation comes back through the log, not here.
async function write(topicId, opType, payload) {
	try {
		await createOperation(topicId, opType, payload);
		return true;
	} catch (error) {
		console.error(error);
		showToast('No s’ha pogut desar');
		return false;
	}
}

function newKey() {
	const bytes = crypto.getRandomValues(new Uint8Array(8));
	return [...bytes].map(byte => byte.toString(16).padStart(2, '0')).join('');
}

// ---- The lobby ----

const openKey = signal(null);

function title(state, nameMap) {
	const [x, o] = state.players.map(author => (author ? nameOf(author, nameMap) : null));
	if (o) return `${x} contra ${o}`;
	return state.players[0] === myId ? 'La teva partida' : `Partida de ${x}`;
}

function standing(state, nameMap) {
	const [x, o] = state.players;
	if (!o) return x === myId ? 'Esperant que algú s’hi apunti' : 'Busca rival';
	if (state.winner !== null) return `Ha guanyat ${nameOf(state.players[state.winner], nameMap)}`;
	if (state.draw) return 'Empat';
	const next = state.players[state.turn];
	return next === myId ? 'Et toca a tu' : `Li toca a ${nameOf(next, nameMap)}`;
}

drawWhenChanged(
	() => ({ list: games(), nameMap: names() }),
	({ list, nameMap }) => {
		document.getElementById('games').replaceChildren(
			...list.map(game => {
				const open = el('button', '', el('strong', '', title(game.state, nameMap)), el('small', '', standing(game.state, nameMap)));
				open.type = 'button';
				open.addEventListener('click', () => (openKey.value = game.key));
				return el('li', '', open);
			}),
		);
		document.getElementById('no-games').hidden = list.length > 0;
		document.getElementById('name-button').textContent = nameMap.get(myId) ?? 'El teu nom';
	},
);

document.getElementById('new-game').addEventListener('click', async () => {
	const key = newKey();
	const topicId = await topic('game', key);
	if (!(await write(topicId, 'start', {}))) return;
	if (await write(lobby, 'announce', { key })) openKey.value = key;
});

// ---- One game ----

const canvas = document.getElementById('board');
const pen = canvas.getContext('2d');
const openGame = reactive(() => games().find(game => game.key === openKey.value) ?? null);

drawWhenChanged(
	() => ({ game: openGame(), nameMap: names() }),
	({ game, nameMap }) => {
		document.getElementById('lobby').hidden = game !== null;
		document.getElementById('game').hidden = game === null;
		if (!game) return;
		const { state } = game;
		document.getElementById('game-title').textContent = title(state, nameMap);
		document.getElementById('status').textContent = standing(state, nameMap);
		document.getElementById('join').hidden = state.players[1] !== null || state.players[0] === myId;
		paintWithAppearing(game.key, state);
	},
);

// Back as the phone's own apps go back: iOS with a chevron, Android with
// Material's arrow. The app says which look it shows in the tool's address;
// `auto` is the platform's own.
const theme = new URLSearchParams(location.search).get('theme');
// As Framework7 decides: iPhones and iPads, iPadOS included, which says it
// is a Mac with a touch screen.
const looksLikeIos =
	theme === 'ios' ||
	(theme !== 'md' &&
		(/iPhone|iPad|iPod/.test(navigator.userAgent) ||
			(/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1)));
const back = document.getElementById('back');
back.innerHTML = looksLikeIos
	? '<svg viewBox="0 0 12 20" width="12" height="20" aria-hidden="true"><path d="M10 2 2 10l8 8" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/></svg>'
	: '<svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true"><path d="M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z" fill="currentColor"/></svg>';
back.addEventListener('click', () => (openKey.value = null));

document.getElementById('join').addEventListener('click', () => {
	const game = openGame();
	if (game) write(game.topicId, 'join', { start: game.state.start.hash });
});

canvas.addEventListener('pointerup', event => {
	const game = openGame();
	if (!game) return;
	const { state } = game;
	const over = state.winner !== null || state.draw;
	if (over || !state.last || state.players[state.turn] !== myId) return;
	const box = canvas.getBoundingClientRect();
	const column = Math.min(2, Math.floor(((event.clientX - box.left) / box.width) * 3));
	const row = Math.min(2, Math.floor(((event.clientY - box.top) / box.height) * 3));
	const cell = row * 3 + column;
	if (state.board[cell] === null) write(game.topicId, 'move', { after: state.last.hash, cell });
});

// ---- Drawing the board ----

// The newest mark grows in over a few frames: the game loop runs only while
// something moves, and the board is still the rest of the time.
const APPEAR_MS = 250;
let shown = { key: null, last: null };
let appearing = null;

function paintWithAppearing(key, state) {
	const newest = state.last?.type === 'move' ? state.last.hash : null;
	if (key !== shown.key) {
		cancelAnimationFrame(appearing);
		appearing = null;
	}
	if (key === shown.key && newest !== null && newest !== shown.last) {
		const startedAt = performance.now();
		cancelAnimationFrame(appearing);
		const frame = now => {
			const progress = Math.min(1, (now - startedAt) / APPEAR_MS);
			paint(state, progress);
			appearing = progress < 1 ? requestAnimationFrame(frame) : null;
		};
		appearing = requestAnimationFrame(frame);
	} else if (appearing === null) {
		paint(state, 1);
	}
	shown = { key, last: newest };
}

function fitCanvas() {
	const size = Math.min(canvas.parentElement.clientWidth - 32, 360);
	canvas.style.width = canvas.style.height = `${size}px`;
	canvas.width = canvas.height = Math.round(size * devicePixelRatio);
	return canvas.width;
}

function paint(state, newestGrowth) {
	const size = fitCanvas();
	const cellSize = size / 3;
	const colors = getComputedStyle(document.documentElement);
	const color = name => colors.getPropertyValue(name).trim();
	pen.clearRect(0, 0, size, size);
	pen.lineCap = 'round';

	pen.strokeStyle = color('--line');
	pen.lineWidth = size / 60;
	for (const at of [1, 2]) {
		pen.beginPath();
		pen.moveTo(at * cellSize, size * 0.04);
		pen.lineTo(at * cellSize, size * 0.96);
		pen.moveTo(size * 0.04, at * cellSize);
		pen.lineTo(size * 0.96, at * cellSize);
		pen.stroke();
	}

	pen.lineWidth = size / 30;
	state.board.forEach((mark, cell) => {
		if (mark === null) return;
		const growth = cell === state.lastCell ? newestGrowth : 1;
		const centerX = (cell % 3) * cellSize + cellSize / 2;
		const centerY = Math.floor(cell / 3) * cellSize + cellSize / 2;
		const reach = cellSize * 0.28 * growth;
		pen.strokeStyle = color(mark === 0 ? '--x' : '--o');
		pen.beginPath();
		if (mark === 0) {
			pen.moveTo(centerX - reach, centerY - reach);
			pen.lineTo(centerX + reach, centerY + reach);
			pen.moveTo(centerX + reach, centerY - reach);
			pen.lineTo(centerX - reach, centerY + reach);
		} else {
			pen.arc(centerX, centerY, reach, 0, Math.PI * 2);
		}
		pen.stroke();
	});

	if (state.line && newestGrowth === 1) {
		const center = cell => [(cell % 3) * cellSize + cellSize / 2, Math.floor(cell / 3) * cellSize + cellSize / 2];
		const [fromX, fromY] = center(state.line[0]);
		const [toX, toY] = center(state.line[2]);
		pen.strokeStyle = color('--fg');
		pen.lineWidth = size / 40;
		pen.beginPath();
		pen.moveTo(fromX, fromY);
		pen.lineTo(toX, toY);
		pen.stroke();
	}
}

addEventListener('resize', () => {
	const game = openGame();
	if (game) paint(game.state, 1);
});

// ---- Your name ----

const nameDialog = document.getElementById('name-dialog');
const nameInput = document.getElementById('name-input');

document.getElementById('name-button').addEventListener('click', () => {
	nameInput.value = names().get(myId) ?? '';
	nameDialog.showModal();
});

nameDialog.addEventListener('close', () => {
	const name = nameInput.value.trim().slice(0, 40);
	if (nameDialog.returnValue === 'save' && name.length > 0) write(lobby, 'set-name', { name });
});
