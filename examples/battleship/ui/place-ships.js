import { boardOf } from './board.js';
import { cellsOfShips, closestPlace, movedBy, shuffledShips, SIDE } from './fleet.js';
import { toast } from './lib/screens.js';

/** Moving this person's ships about before a match. `play` gets them, and resolves once they are written, or not. */
export function PlaceShips({ play }, { $h, $ref }) {
	const ships = $ref(shuffledShips());
	// The ship under the finger, which may pass over the others.
	const held = $ref(null);
	const isWriting = $ref(false);

	const cellUnder = ({ currentTarget, clientX, clientY }) => {
		// The sea is a square within what is touched, which may be wider or taller.
		const box = currentTarget.querySelector('.sea').getBoundingClientRect();
		return { row: Math.floor(((clientY - box.top) / box.height) * SIDE), column: Math.floor(((clientX - box.left) / box.width) * SIDE) };
	};

	const pickUp = event => {
		if (held.value || isWriting.value) return;
		const { row, column } = cellUnder(event);
		const ship = cellsOfShips(ships.value).findIndex(cells => cells.includes(row * SIDE + column));
		if (ship === -1) return;
		event.currentTarget.setPointerCapture(event.pointerId);
		held.value = { ship, row, column, place: ships.value[ship], isMoved: false };
	};

	const drag = event => {
		if (!held.value) return;
		const { ship, row, column } = held.value;
		const now = cellUnder(event);
		const place = movedBy(ship, ships.value[ship], now.row - row, now.column - column);
		if (place.cell !== held.value.place.cell) held.value = { ...held.value, place, isMoved: true };
	};

	const letGo = () => {
		if (!held.value) return;
		const { ship, place, isMoved } = held.value;
		const wanted = isMoved ? place : { ...place, vertical: !place.vertical };
		const settled = closestPlace(ships.value, ship, wanted);
		if (settled.vertical !== wanted.vertical) toast('Girat no hi cap: mou-ne un altre abans');
		ships.value = ships.value.with(ship, settled);
		held.value = null;
	};

	const putBack = () => (held.value = null);
	const shuffle = () => (ships.value = shuffledShips());

	const ready = async () => {
		if (isWriting.value) return;
		isWriting.value = true;
		await play(ships.value);
		isWriting.value = false;
	};

	return () => {
		const shown = held.value ? ships.value.with(held.value.ship, held.value.place) : ships.value;
		const drawn = cellsOfShips(shown).map((cells, ship) => ({ cells, isHeld: ship === held.value?.ship }));
		return $h`
		<div class="game display-flex flex-direction-column align-items-center">
			<div class="board no-swipeback placing" @pointerdown=${pickUp} @pointermove=${drag} @pointerup=${letGo} @pointercancel=${putBack}>
				${boardOf($h, { id: 'my-ships', label: 'Els teus vaixells', ships: drawn })}
			</div>
			<div class="grid grid-cols-2 grid-gap align-self-stretch">
				<a href="#" class=${`button button-tonal button-round button-large ${isWriting.value ? 'disabled' : ''}`} id="shuffle" @click.prevent=${shuffle}>Barreja</a>
				<a href="#" class=${`button button-fill button-round button-large ${isWriting.value ? 'disabled' : ''}`} id="ready" @click.prevent=${ready}>A punt</a>
			</div>
		</div>`;
	};
}
