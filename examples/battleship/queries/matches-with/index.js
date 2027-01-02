export function query({ other }, ctx) {
	const me = ctx.me();
	const topic = ctx.topic('pair', [me, other].sort().join('-'));
	const promiseOf = fleet => ctx.query('promise-of', fleet);
	return { topic, matches: matchesOfPair(ctx.operationsInOrder(topic), [me, other], promiseOf) };
}

/** Whose ships were not where they had promised, or who did not say the truth about a shot. */
function cheatersIn({ fleetOf, shots, reveals }, promiseOf) {
	const isTrue = (author, { ships, salt }) => {
		if (promiseOf({ ships, salt }) !== fleetOf[author] || !areWellPlaced(ships)) return false;
		const received = shots.filter(shot => shot.author !== author);
		const cells = received.map(({ cell }) => cell);
		return received.every(({ cell, result }, at) => result === resultOfShot(ships, cells.slice(0, at), cell));
	};
	return Object.entries(reveals).filter(([author, reveal]) => !isTrue(author, reveal)).map(([author]) => author);
}

/**
 * What two people have played with each other, oldest first, from the
 * operations of their topic. Anyone can write in the topic, and what others write
 * is left out. Each names the one before it in `after`, and a `start` the last
 * answer of the match before. Of two that follow the same one, the first counts,
 * and an author's log keeps its order, so nobody takes one back. If both start at
 * once, it is the match that went on.
 */
function matchesOfPair(ops, pair, promiseOf) {
	const following = new Map();
	for (const op of ops.filter(({ author }) => pair.includes(author))) {
		const key = `${op.type} ${op.payload.after ?? ''}`;
		following.set(key, [...(following.get(key) ?? []), op]);
	}
	const allAfter = (type, hash = '') => following.get(`${type} ${hash}`) ?? [];
	const firstAfter = (type, hash) => allAfter(type, hash)[0];
	const otherThan = player => pair.find(person => person !== player);

	const matches = [];
	let previousEnd;
	for (;;) {
		const starts = allAfter('start', previousEnd);
		const start = starts.find(({ hash }) => firstAfter('join', hash)) ?? starts[0];
		if (!start) return matches;
		const join = firstAfter('join', start.hash);
		const shots = [];
		let last = join ?? start;
		for (let shot = join && firstAfter('shoot', join.hash); shot; shot = firstAfter('shoot', last.hash)) {
			const answer = firstAfter('answer', shot.hash);
			shots.push({ hash: shot.hash, author: shot.author, cell: shot.payload.cell, ...(answer && { result: answer.payload.result }) });
			last = answer ?? shot;
			if (!answer) break;
		}

		const sunkBy = player => shots.filter(({ author, result }) => author === player && result === 'sunk').length;
		const sinker = pair.find(player => sunkBy(player) === SHIP_LENGTHS.length) ?? null;
		const reveals = Object.fromEntries(
			(sinker ? allAfter('reveal', last.hash) : []).slice().reverse().map(({ author, payload: { ships, salt } }) => [author, { ships, salt }]),
		);
		const lostStart = starts.find(({ author }) => author !== start.author);
		const match = {
			id: start.hash,
			// Of whoever of the two did not start, and had started another at once.
			...(lostStart && { lostFleet: lostStart.payload.fleet }),
			isJoined: Boolean(join),
			fleetOf: Object.fromEntries([start, join].filter(Boolean).map(op => [op.author, op.payload.fleet])),
			shots,
			last: { hash: last.hash, author: last.author, type: last.type, timestamp: last.timestamp },
			isOver: sinker !== null,
			// Whoever has to do something for it to go on.
			next: ['start', 'shoot'].includes(last.type) ? otherThan(last.author) : last.author,
			reveals,
		};
		const cheaters = cheatersIn(match, promiseOf);
		const honest = pair.filter(player => !cheaters.includes(player));
		const fairWinner = honest.length === 2 ? sinker : (honest[0] ?? null);
		matches.push({
			...match,
			cheaters,
			isChecked: pair.every(player => player in reveals),
			// Not before they show their ships: a cheat would never do it.
			winner: sinker in reveals ? fairWinner : null,
		});
		if (!sinker) return matches;
		previousEnd = last.hash;
	}
}

// ---- Where ships are ----

// As in `ui/fleet.js`.
const SIDE = 8;
const SHIP_LENGTHS = [4, 3, 3, 2];

const rowOf = cell => Math.floor(cell / SIDE);
const columnOf = cell => cell % SIDE;

const cellsAt = ({ cell, vertical }, length) => Array.from({ length }, (_, at) => cell + at * (vertical ? SIDE : 1));
const cellsOfShips = ships => ships.map((place, ship) => cellsAt(place, SHIP_LENGTHS[ship]));

const isInside = ({ cell, vertical }, length) => (vertical ? rowOf(cell) : columnOf(cell)) + length <= SIDE;
const areTouching = (one, other) => Math.abs(rowOf(one) - rowOf(other)) <= 1 && Math.abs(columnOf(one) - columnOf(other)) <= 1;

function fits(ships, ship, place) {
	if (!isInside(place, SHIP_LENGTHS[ship])) return false;
	const taken = cellsOfShips(ships).filter((_, other) => other !== ship).flat();
	return !cellsAt(place, SHIP_LENGTHS[ship]).some(cell => taken.some(other => areTouching(cell, other)));
}

const areWellPlaced = ships => ships.every((place, ship) => fits(ships, ship, place));

function resultOfShot(ships, earlierCells, cell) {
	const hitShip = cellsOfShips(ships).find(cells => cells.includes(cell));
	if (!hitShip) return 'water';
	return hitShip.every(other => other === cell || earlierCells.includes(other)) ? 'sunk' : 'hit';
}
