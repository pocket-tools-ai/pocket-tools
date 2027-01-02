import { boardOf } from './board.js';
import { cellsOfShips, SHIP_LENGTHS, sunkShipsFrom } from './fleet.js';
import { avatarOf, introduceMyself, myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { navbarClass } from './lib/screens.js';
import { myFleet } from './my-fleets.js';
import { canShoot, followMatchesWith, historyWith, isGoingOn, isMyTurn, isRequest, playWith, redrawWithMatches, shootAt } from './my-matches.js';
import { PlaceShips } from './place-ships.js';

const RESULTS = { water: 'aigua', hit: 'tocat', sunk: 'enfonsat' };

export function resultText({ winner, cheaters }, theirName) {
	if (winner === myId) return 'Has guanyat';
	if (winner) return `Ha guanyat ${theirName}`;
	return cheaters.length === 2 ? 'No ha guanyat ningú' : 'Falta comprovar qui ha guanyat';
}

function statusOf(match, theirName) {
	if (!match) return { title: 'Posa els teus vaixells' };
	if (match.isOver) return { title: resultText(match, theirName), more: honestyText(match, theirName) };
	if (isRequest(match)) return { title: `${theirName} vol jugar` };
	if (!match.isJoined) return { title: `Esperant ${theirName}`, more: 'Quan posi els seus vaixells, farà el primer tret.' };
	if (!myFleet(match.fleetOf[myId])) return { title: 'Falten els teus vaixells', more: 'Obre l’eina al mòbil on els vas posar.' };
	if (!canShoot(match)) return { title: `Esperant ${theirName}`, more: 'Quan obri l’eina sabràs si has tocat res.' };
	return { title: 'Et toca: tria on dispares', more: match.shots.length > 0 ? lastShotsText(match) : 'Comences tu.' };
}

function lastShotsText({ shots }) {
	const mine = shots.findLast(({ author }) => author === myId);
	const theirs = shots.findLast(({ author }) => author !== myId);
	return [mine && `El teu tret: ${RESULTS[mine.result]}`, theirs && `El seu: ${RESULTS[theirs.result]}`].filter(Boolean).join(' · ');
}

function honestyText({ cheaters, isChecked }, theirName) {
	if (cheaters.length === 2) return 'Tots dos heu fet trampes.';
	if (cheaters.length === 1) return cheaters[0] === myId ? 'Trampes: els teus vaixells no eren on deies.' : 'Trampes: els seus vaixells no eren on deia.';
	return isChecked ? 'Comprovat: ningú ha fet trampes.' : `Quan ${theirName} obri l’eina, ensenyarà on eren els seus vaixells.`;
}

const shotsOf = (match, player) => match.shots.filter(({ author }) => author === player);
const marksOf = shots => new Map(shots.map(({ cell, result }) => [cell, result ?? 'waiting']));

function shipsDrawn(ships, shots) {
	const hits = shots.filter(({ result }) => result !== 'water').map(({ cell }) => cell);
	return cellsOfShips(ships).map(cells => ({ cells, isSunk: cells.every(cell => hits.includes(cell)) }));
}

/** What this person can see of the other's: those sunk, and all once revealed. */
function theirShips(match, other) {
	const shots = shotsOf(match, myId);
	const reveal = match.reveals[other];
	return reveal ? shipsDrawn(reveal.ships, shots) : sunkShipsFrom(shots).map(cells => ({ cells, isSunk: true }));
}

/** How long each of the other's ships is, and whether it is sunk. */
function theirShipsLeft(match) {
	const sunkLengths = sunkShipsFrom(shotsOf(match, myId)).map(({ length }) => length);
	return SHIP_LENGTHS.map(length => {
		const at = sunkLengths.indexOf(length);
		if (at !== -1) sunkLengths.splice(at, 1);
		return { length, isSunk: at !== -1 };
	});
}

export async function Match(props, context) {
	const { $h, $ref } = context;
	const other = props.player;
	const people = await follow(context, 'people');
	await followMatchesWith(other);
	redrawWithMatches(context);

	// Another match is only on this device until the ships are placed, which is
	// what tells the other.
	const isStartingAnother = $ref(context.$f7route.path.endsWith('/new/') && !isGoingOn(historyWith(other).now));
	const matchNow = () => {
		const { now } = historyWith(other);
		return isStartingAnother.value && now?.isOver ? null : now;
	};
	const playAgain = () => (isStartingAnother.value = true);
	const play = async ships => {
		if ((await introduceMyself()) && (await playWith(other, ships))) isStartingAnother.value = false;
	};

	const aim = $ref(null);
	const isShooting = $ref(false);
	const aimAt = ({ target }) => {
		const cell = Number(target.closest('.cell')?.dataset.cell ?? NaN);
		const match = matchNow();
		if (Number.isNaN(cell) || !canShoot(match) || shotsOf(match, myId).some(shot => shot.cell === cell)) return;
		aim.value = cell;
	};
	const shoot = async () => {
		// A second tap before the first is written would shoot twice.
		if (isShooting.value || aim.value === null || !canShoot(matchNow())) return;
		isShooting.value = true;
		if (await shootAt(other, aim.value)) aim.value = null;
		isShooting.value = false;
	};

	const player = (person, won, isNext) => $h`
		<div class=${`player display-flex align-items-center ${isNext ? 'player-next' : ''}`} key=${person}>
			${avatarOf($h, people.value, person)}
			<div class="player-won">${won}</div>
		</div>`;

	const shipLeft = ({ length, isSunk }, ship) => $h`
		<span key=${`left-${ship}`} class=${`ship-left ${isSunk ? 'ship-left-sunk' : ''}`} style=${{ width: `${length * 14}px` }}></span>`;

	const boards = match => {
		const [mine, theirs] = [shotsOf(match, myId), shotsOf(match, other)];
		const marks = marksOf(mine);
		if (aim.value !== null && canShoot(match)) marks.set(aim.value, 'aim');
		const myShips = match.reveals[myId]?.ships ?? myFleet(match.fleetOf[myId])?.ships ?? [];
		const left = theirShipsLeft(match);
		return $h`
		<div class="game display-flex flex-direction-column align-items-center" key="boards">
			<div class="board" @click=${aimAt}>
				${boardOf($h, { id: 'their-sea', label: 'El mar de l’altre', isTarget: true, ships: theirShips(match, other), marks, newest: mine.findLast(({ result }) => result)?.cell })}
			</div>
			<div class="display-flex align-self-stretch align-items-flex-end below">
				<div class="my-board">${boardOf($h, { id: 'my-sea', label: 'Els teus vaixells', ships: shipsDrawn(myShips, theirs), marks: marksOf(theirs), newest: theirs.at(-1)?.cell })}</div>
				<div class="shooting">
					<div class="quiet">Li queden</div>
					<div class="display-flex flex-wrap ships-left margin-top-half margin-bottom" role="img" aria-label=${`Vaixells que li queden: ${left.filter(({ isSunk }) => !isSunk).length}`}>${left.map(shipLeft)}</div>
					${match.isOver
						? $h`<a href="#" key="again" class="button button-fill button-round button-large" id="again" @click.prevent=${playAgain}>Torna-hi</a>`
						: $h`<a href="#" key="shoot" class=${`button button-fill button-round button-large ${aim.value === null || isShooting.value || !canShoot(match) ? 'disabled' : ''}`} id="shoot" @click.prevent=${shoot}>Dispara</a>`}
				</div>
			</div>
		</div>`;
	};

	return () => {
		const { now, previous, mine, theirs } = historyWith(other);
		const match = matchNow();
		const isPlacing = !match || isRequest(match);
		const theirName = nameOf(people.value, other);
		const { title, more } = statusOf(match, theirName);
		// Whoever plays again at once would leave the other without knowing how it ended.
		const lastResult = now && isRequest(now) && previous && `${resultText(previous, theirName)} l’última partida. `;
		return $h`
		<div class="page" data-name="match">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title" id="match-title">${theirName}</div>
				</div>
			</div>
			<div class="page-content">
				<div class="play-area display-flex flex-direction-column align-items-center">
					<div class="players display-flex">
						${player(myId, mine, isMyTurn(match) || !match)}
						${player(other, theirs, isGoingOn(match) && !isMyTurn(match))}
					</div>
					<div class="text-align-center">
						<div class="status" id="status">${title}</div>
						<div class="quiet" id="status-more">${isPlacing ? `${lastResult || ''}Arrossega els vaixells, i toca’ls per girar-los. Entre ells no es poden tocar.` : more}</div>
					</div>
					${isPlacing ? $h`<div class="game display-flex flex-direction-column" key="placing"><${PlaceShips} play=${play} /></div>` : boards(match)}
				</div>
			</div>
		</div>`;
	};
}
