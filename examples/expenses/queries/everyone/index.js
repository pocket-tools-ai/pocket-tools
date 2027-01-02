export function query(_input, ctx) {
	const { me, profiles } = ctx.query('people');
	const { entries, owners } = ctx.query('ledger');
	const known = {};
	for (const { isExpense, payer, shares, from, to } of entries)
		for (const person of isExpense ? [payer, ...Object.keys(shares)] : [from, to]) known[person] = { name: nameWithoutTool(person) ?? '' };
	for (const [person, owner] of Object.entries(owners)) if (known[owner]) known[owner] = { name: nameWithoutTool(person) };
	return { me, profiles: { ...(me && { [me]: { name: '' } }), ...known, ...profiles } };
}

const nameWithoutTool = person => (person.startsWith('name:') ? person.slice(5) : null);
