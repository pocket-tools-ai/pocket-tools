export function mutate({ title, amount, day, paid_by, among }, ctx) {
	const { me, profiles } = ctx.query('everyone');
	const everyone = Object.keys(profiles).sort();
	// Whoever is not here yet takes part by name.
	const personNamed = name => {
		const tidy = name.trim().replace(/\s+/g, ' ');
		return everyone.find(person => profiles[person].name.toLowerCase() === tidy.toLowerCase()) ?? `name:${tidy}`;
	};
	ctx.createOperation(ctx.topic('expenses'), 'add-expense', {
		title: title.trim(),
		amount: Math.round(amount * 100),
		day,
		payer: paid_by === undefined ? me : personNamed(paid_by),
		among: among === undefined ? everyone : [...new Set(among.map(personNamed))].sort(),
	});
	return { added: 1 };
}
