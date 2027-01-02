import { write } from './lib/screens.js';

// `columns` is what `queries/columns/` gives.

const byPosition = (a, b) => a.position - b.position || (a.hash < b.hash ? -1 : 1);

// Someone may have just removed the column: what is put there goes where its cards went.
export const cardsIn = (columns, column) => columns.find(({ id }) => id === column)?.cards ?? [];

export const findCard = (columns, hash) => columns.flatMap(({ cards }) => cards).find(card => card.hash === hash);

// ---- Where a card goes ----

// Not in the very middle: two people who put a card in the same place at once
// would give both the same position, and nothing could go between them.
function positionBetween(before, after) {
	const lowest = before ?? (after ?? 1) - 1;
	const highest = after ?? lowest + 1;
	return lowest + (highest - lowest) * (0.25 + Math.random() / 2);
}

/** `{ column, position }` right before the card `before`, or after all of them without it. */
export function placeIn(columns, column, { before, moving } = {}) {
	const cards = cardsIn(columns, column).filter(({ hash }) => hash !== moving);
	const found = cards.findIndex(({ hash }) => hash === before);
	const index = found === -1 ? cards.length : found;
	return { column, position: positionBetween(cards[index - 1]?.position, cards[index]?.position) };
}

/** As the board will be once the card is moved. */
export function withCardAt(columns, card, { column, position }) {
	return columns.map(one => {
		const others = one.cards.filter(({ hash }) => hash !== card.hash);
		return { ...one, cards: one.id === column ? [...others, { ...card, position }].sort(byPosition) : others };
	});
}

export const editCard = (card, changes) => write('edit-card', { card: card.hash, ...changes });
export const moveCard = (card, place) => write('move-card', { card: card.hash, ...place });
