const byPosition = (a, b) => a.position - b.position || (a.hash < b.hash ? -1 : 1);

// Operations come after those they name, so a card is always here before what
// is about it, unless it was removed.
export function query(_input, ctx) {
	// Nobody writes the first ones, or two people opening an empty board would each make theirs.
	const columns = new Map([['todo', 'Per fer'], ['doing', 'Fent'], ['done', 'Fet']].map(([id, name]) => [id, { id, name }]));
	const removedColumns = new Map();
	const cards = new Map();

	const putCard = (card, column, position) => {
		// Someone may put it in a column that another has just removed: it goes where its cards went.
		while (removedColumns.has(column)) {
			const { cardsTo, moveBy } = removedColumns.get(column);
			column = cardsTo;
			position += moveBy;
		}
		const wasTakenFromDone = card.column === 'done' && columns.has('done');
		if (column !== card.column) card.done = column === 'done' || (card.done && !wasTakenFromDone);
		Object.assign(card, { column, position });
	};

	for (const { hash, type, payload } of ctx.operationsInOrder(ctx.topic('board'))) {
		if (type === 'add-column') columns.set(hash, { id: hash, name: payload.name.trim() });
		if (type === 'edit-column' && columns.has(payload.column)) {
			Object.assign(columns.get(payload.column), { name: payload.name.trim(), lastEdit: hash });
		}
		if (type === 'remove-column' && columns.has(payload.column)) {
			let cardsTo = payload.cardsTo;
			while (removedColumns.has(cardsTo)) cardsTo = removedColumns.get(cardsTo).cardsTo;
			// Two people may each remove one of the last two into the other: the second stays.
			if (cardsTo !== payload.column) {
				columns.delete(payload.column);
				removedColumns.set(payload.column, payload);
				for (const card of cards.values()) if (card.column === payload.column) putCard(card, card.column, card.position);
			}
		}

		if (type === 'add-card') {
			const card = { hash, title: payload.title.trim(), done: false };
			putCard(card, payload.column, payload.position);
			cards.set(hash, card);
		}
		if (type === 'remove-card') cards.delete(payload.card);
		const card = cards.get(payload.card);
		if (!card) continue;
		card.lastChange = hash;
		if (type === 'edit-card') {
			const { title = card.title, notes = card.notes, person = card.person, due = card.due, done = card.done } = payload;
			Object.assign(card, { title: title.trim(), notes, person, due, done });
		}
		if (type === 'move-card') {
			putCard(card, payload.column, payload.position);
			card.lastMove = hash;
		}
	}

	const cardsOf = ({ id }) => [...cards.values()].filter(({ column }) => column === id).sort(byPosition);
	return [...columns.values()].map(column => ({ ...column, cards: cardsOf(column) }));
}
