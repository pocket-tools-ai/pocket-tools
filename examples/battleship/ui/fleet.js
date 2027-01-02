// Where ships can be, and what a shot does to them. A place is `{ cell, vertical }`,
// `cell` being its first, 0–63, left to right and top to bottom. `ships` are four
// places, in the order of `SHIP_LENGTHS`.
export const SIDE = 8;
export const SHIP_LENGTHS = [4, 3, 3, 2];
export const CELLS = Array.from({ length: SIDE * SIDE }, (_, cell) => cell);

export const rowOf = cell => Math.floor(cell / SIDE);
export const columnOf = cell => cell % SIDE;

const cellsAt = ({ cell, vertical }, length) => Array.from({ length }, (_, at) => cell + at * (vertical ? SIDE : 1));
export const cellsOfShips = ships => ships.map((place, ship) => cellsAt(place, SHIP_LENGTHS[ship]));

const isInside = ({ cell, vertical }, length) => (vertical ? rowOf(cell) : columnOf(cell)) + length <= SIDE;
const areTouching = (one, other) => Math.abs(rowOf(one) - rowOf(other)) <= 1 && Math.abs(columnOf(one) - columnOf(other)) <= 1;

// Ships never touch, not even at a corner: so the hits in a row are one ship.
function fits(ships, ship, place) {
	if (!isInside(place, SHIP_LENGTHS[ship])) return false;
	const taken = cellsOfShips(ships).filter((_, other) => other !== ship).flat();
	return !cellsAt(place, SHIP_LENGTHS[ship]).some(cell => taken.some(other => areTouching(cell, other)));
}

/** The closest to `wanted` where the ship fits, or where it was if there is no room. */
export function closestPlace(ships, ship, wanted) {
	const distance = ({ cell }) => Math.hypot(rowOf(cell) - rowOf(wanted.cell), columnOf(cell) - columnOf(wanted.cell));
	const places = CELLS.map(cell => ({ cell, vertical: wanted.vertical })).filter(place => fits(ships, ship, place));
	return places.sort((one, other) => distance(one) - distance(other))[0] ?? ships[ship];
}

/** As far as the whole ship stays on the board, over others or not. */
export function movedBy(ship, { cell, vertical }, rows, columns) {
	const last = SIDE - SHIP_LENGTHS[ship];
	const between = (at, most) => Math.min(most, Math.max(0, at));
	return {
		cell: between(rowOf(cell) + rows, vertical ? last : SIDE - 1) * SIDE + between(columnOf(cell) + columns, vertical ? SIDE - 1 : last),
		vertical,
	};
}

export function shuffledShips() {
	const ships = [];
	while (ships.length < SHIP_LENGTHS.length) {
		const places = CELLS.flatMap(cell => [{ cell, vertical: false }, { cell, vertical: true }]).filter(place => fits(ships, ships.length, place));
		ships.push(places[Math.floor(Math.random() * places.length)]);
	}
	return ships;
}

/** The cells of each ship that is known to be sunk, from the shots at it. */
export function sunkShipsFrom(shots) {
	const hits = shots.filter(({ result }) => result === 'hit' || result === 'sunk').map(({ cell }) => cell);
	return shots
		.filter(({ result }) => result === 'sunk')
		.map(({ cell }) => {
			const ship = new Set([cell]);
			// A set goes on through what is added to it on the way.
			for (const known of ship) hits.filter(hit => areTouching(hit, known)).forEach(hit => ship.add(hit));
			return [...ship].sort((one, other) => one - other);
		});
}

// ---- Promising where they are without saying it ----

/** Without it, trying every fleet there can be would find the one of a promise. */
export const newSalt = () => [...crypto.getRandomValues(new Uint8Array(16))].map(byte => byte.toString(16).padStart(2, '0')).join('');
