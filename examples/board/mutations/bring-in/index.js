export function mutate({ original }, ctx) {
	if (ctx.operationsInOrder(ctx.topic('board')).length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	writeAll(ctx.queryTool('export-board', {}, { tool: original }), ctx);
}

const START_COLUMNS = { todo: 'Per fer', doing: 'Fent', done: 'Fet' };

function writeAll({ columns }, ctx) {
	const write = (type, payload) => ctx.createOperation(ctx.topic('board'), type, payload).hash;
	const columnFor = ({ start, name }) => {
		if (!start) return write('add-column', { name });
		if (name !== START_COLUMNS[start]) write('edit-column', { column: start, name });
		return start;
	};
	const written = columns.map(column => {
		const id = columnFor(column);
		for (const [position, { title, done, ...rest }] of column.cards.entries()) {
			const card = write('add-card', { title, column: id, position });
			// In the column of what is done, a card is done from the start.
			const changes = { ...rest, ...(done !== (id === 'done') && { done }) };
			if (Object.keys(changes).length > 0) write('edit-card', { card, ...changes });
		}
		return id;
	});
	const removed = Object.keys(START_COLUMNS).filter(column => !written.includes(column));
	for (const column of removed) write('remove-column', { column, cardsTo: written[0], moveBy: 0 });
}
