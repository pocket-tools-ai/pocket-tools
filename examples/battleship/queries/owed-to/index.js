export function query({ other }, ctx) {
	const me = ctx.me();
	const fleets = ctx.query('my-fleets');
	return ctx.query('matches-with', { other }).matches.flatMap(({ last, lostFleet, isJoined, isOver, next, shots, fleetOf, reveals }) => {
		const after = last.hash;
		// Both had started at once, so this person's ships are already placed.
		if (!isJoined && last.author !== me && lostFleet) return [{ type: 'join', payload: { after, fleet: lostFleet } }];
		const fleet = fleets[fleetOf[me]];
		if (!fleet) return [];
		if (isOver) return me in reveals ? [] : [{ type: 'reveal', payload: { after, ...fleet } }];
		if (last.type !== 'shoot' || next !== me) return [];
		const cells = shots.filter(({ author }) => author !== me).map(({ cell }) => cell);
		return [{ type: 'answer', payload: { after, result: resultOfShot(fleet.ships, cells.slice(0, -1), cells.at(-1)) } }];
	});
}

// As in `ui/fleet.js`.
const SIDE = 8;
const SHIP_LENGTHS = [4, 3, 3, 2];

const cellsAt = ({ cell, vertical }, length) => Array.from({ length }, (_, at) => cell + at * (vertical ? SIDE : 1));
const cellsOfShips = ships => ships.map((place, ship) => cellsAt(place, SHIP_LENGTHS[ship]));

function resultOfShot(ships, earlierCells, cell) {
	const hitShip = cellsOfShips(ships).find(cells => cells.includes(cell));
	if (!hitShip) return 'water';
	return hitShip.every(other => other === cell || earlierCells.includes(other)) ? 'sunk' : 'hit';
}
