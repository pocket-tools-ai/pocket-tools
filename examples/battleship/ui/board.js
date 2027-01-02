import { CELLS, columnOf, rowOf } from './fleet.js';

const nameOfCell = cell => `${'ABCDEFGH'[columnOf(cell)]}${rowOf(cell) + 1}`;

const MARKS = { water: 'aigua', hit: 'tocat', sunk: 'enfonsat', waiting: 'esperant resposta', aim: 'on dispares' };

const placeOf = cells => ({
	gridArea: `${rowOf(cells[0]) + 1} / ${columnOf(cells[0]) + 1} / ${rowOf(cells.at(-1)) + 2} / ${columnOf(cells.at(-1)) + 2}`,
});

/**
 * A board of the sea. `ships` are `{ cells, isSunk, isHeld }`; `marks` a `Map` from
 * a cell to one of `MARKS`, `newest` the cell of the one that has just come.
 */
export function boardOf($h, { id, label, ships, marks = new Map(), newest, isTarget = false }) {
	const sunkCells = ships.filter(({ isSunk }) => isSunk).flatMap(({ cells }) => cells);

	const shipOver = ({ cells, isSunk, isHeld }, ship) => $h`
		<div key=${`ship-${ship}`} class=${`ship ${isSunk ? 'ship-sunk' : ''} ${isHeld ? 'ship-held' : ''}`} style=${placeOf(cells)}></div>`;

	const cellWithMark = cell => {
		const mark = sunkCells.includes(cell) ? 'sunk' : marks.get(cell);
		return $h`
		<div key=${`cell-${cell}`} class="cell" role=${isTarget ? 'button' : 'img'} data-cell=${cell} style=${placeOf([cell])} aria-label=${mark ? `${nameOfCell(cell)}, ${MARKS[mark]}` : nameOfCell(cell)}>
			${mark && $h`<span key=${mark} class=${`mark mark-${mark} ${cell === newest ? 'mark-newest' : ''}`}></span>`}
		</div>`;
	};

	return $h`
	<div class="sea" id=${id} role="group" aria-label=${label}>
		${ships.map(shipOver)}
		${CELLS.map(cellWithMark)}
	</div>`;
}
