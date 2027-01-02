export function query(_input, ctx) {
	const me = ctx.me();
	const ops = ctx.operationsInOrder(ctx.topic('boards'));
	const undone = new Set(ops.filter(({ type }) => type === 'undo').map(({ payload }) => payload.action));
	const standing = ops.filter(({ hash }) => !undone.has(hash));
	// Whatever the order: a list of hashes does not put an erasure after its strokes.
	const erased = new Set(standing.filter(({ type }) => type === 'erase-strokes').flatMap(({ payload }) => payload.strokes));
	const boards = new Map();
	for (const { hash, author, type, payload } of standing) {
		if (type === 'add-board') boards.set(hash, { hash, isMine: author === me, name: '', strokes: [], myActions: [] });
		if (type === 'remove-board') boards.delete(payload.board);
		const board = boards.get(payload.board);
		if (!board || erased.has(hash)) continue;
		if (type === 'rename-board') Object.assign(board, { name: payload.name.trim(), lastRename: hash });
		if (type === 'add-stroke') board.strokes.push({ hash, author, color: payload.color, width: payload.width, points: payload.points });
		if (author === me && (type === 'add-stroke' || type === 'erase-strokes')) board.myActions.push(hash);
	}
	return [...boards.values()];
}
