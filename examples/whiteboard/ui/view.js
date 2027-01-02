// What part of a board is seen, `{ x, y, scale }`: where its middle is on the
// screen and how many pixels a unit of it takes.
import { boundsOf } from './strokes.js';

const SCALE_AT_OPENING = 0.1;
const SMALLEST_SCALE = 0.01;
const LARGEST_SCALE = 1;
const FARTHEST = 1_000_000;

/** Everything drawn, in the middle of `room`, `{ left, top, width, height }` on the screen, and never larger than at opening. */
export function viewOfAll(strokes, room) {
	const bounds = boundsOf(strokes) ?? { left: 0, top: 0, width: 0, height: 0 };
	const scale = Math.min(SCALE_AT_OPENING, room.width / bounds.width, room.height / bounds.height);
	return {
		x: room.left + room.width / 2 - (bounds.left + bounds.width / 2) * scale,
		y: room.top + room.height / 2 - (bounds.top + bounds.height / 2) * scale,
		scale,
	};
}

/** After fingers go from one grip, `{ x, y, spread }`, to another: what was under them still is. */
export function viewMoved(view, before, after) {
	const smallest = Math.min(SMALLEST_SCALE, view.scale);
	const scale = Math.min(LARGEST_SCALE, Math.max(smallest, (view.scale * after.spread) / before.spread));
	const growth = scale / view.scale;
	return { x: after.x - (before.x - view.x) * growth, y: after.y - (before.y - view.y) * growth, scale };
}

const onBoard = (at, offset, scale) => Math.max(-FARTHEST, Math.min(FARTHEST, Math.round((at - offset) / scale)));

export const pointOnBoard = (view, { x, y }) => [onBoard(x, view.x, view.scale), onBoard(y, view.y, view.scale)];
