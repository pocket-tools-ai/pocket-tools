// Drawings weigh: one is enough for an answer.
export function query({ from = 0 }, ctx) {
	const all = ctx.query('all-boards');
	const boards = all.slice(from, from + 1).map(({ name, strokes }) => ({ name, strokes: strokes.map(({ color, width, points }) => ({ color, width, points })) }));
	return { boards, ...(from + 1 < all.length && { next: from + 1 }) };
}
