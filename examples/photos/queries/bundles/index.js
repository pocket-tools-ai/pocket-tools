// The latest one of each person counts.
export function query(_input, ctx) {
	const introduced = ctx.operationsInOrder(ctx.topic('people')).filter(({ type }) => type === 'introduce');
	return Object.fromEntries(introduced.map(({ author, payload }) => [author, payload.bundle]));
}
