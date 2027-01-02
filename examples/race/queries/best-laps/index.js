export function query(_input, ctx) {
	const byCircuit = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('laps'))) {
		if (type !== 'add-lap') continue;
		const { circuit, ...lap } = payload;
		const bestOfEach = byCircuit.get(circuit) ?? byCircuit.set(circuit, new Map()).get(circuit);
		if (lap.time < (bestOfEach.get(author)?.time ?? Infinity)) bestOfEach.set(author, { ...lap, hash, person: author });
	}
	return Object.fromEntries([...byCircuit].map(([circuit, bestOfEach]) => [circuit, [...bestOfEach.values()].sort((one, other) => one.time - other.time)]));
}
