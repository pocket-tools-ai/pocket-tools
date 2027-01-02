// Money is whole cents, so that no sum is ever off by one.
//
// A person is the id of whoever has the tool, or `name:Pere` for whoever takes
// part without it. Once Pere has it and says that he is that Pere, all that was
// written about the name is his.

/** Whoever comes first pays the cents left over: the same on every device, and the sum is exact. */
function splitEqually(amount, among) {
	const each = Math.floor(amount / among.length);
	const leftOver = amount % among.length;
	return [...among].sort().map((person, index) => [person, each + (index < leftOver ? 1 : 0)]);
}

function totalByPerson(amounts) {
	const totals = new Map();
	for (const [person, amount] of amounts) totals.set(person, (totals.get(person) ?? 0) + amount);
	return totals;
}

const pair = (from, to) => JSON.stringify([from, to]);

export function query(_input, ctx) {
	const ops = ctx.operationsInOrder(ctx.topic('expenses'));
	const ownerOfName = new Map();
	for (const { author, type, payload } of ops) {
		if (type !== 'claim-name') continue;
		const person = `name:${payload.name}`;
		if (!ownerOfName.has(person)) ownerOfName.set(person, author);
	}
	const whoIs = person => ownerOfName.get(person) ?? person;

	const byHash = new Map();
	const lastPayments = new Map();
	const firstWritten = new Map();
	const samePayment = new Map();
	for (const { hash, type, payload } of ops) {
		if (type === 'add-expense') byHash.set(hash, { ...payload, hash, isExpense: true });
		if (type === 'edit-expense' && byHash.has(payload.expense)) {
			const { expense, after, ...changes } = payload;
			byHash.set(expense, { ...byHash.get(expense), ...changes, lastEdit: hash });
		}
		if (type === 'add-payment') {
			const { amount, day, after } = payload;
			const [from, to] = [whoIs(payload.from), whoIs(payload.to)];
			// Both may write down the same payment before either sees the other's:
			// alike and after the same one, they are one.
			const payment = JSON.stringify([from, to, amount, after]);
			if (firstWritten.has(payment)) samePayment.set(hash, firstWritten.get(payment));
			else {
				firstWritten.set(payment, hash);
				byHash.set(hash, { hash, from, to, amount, day, isExpense: false });
			}
			lastPayments.set(pair(from, to), hash);
		}
		if (type === 'remove-entry') byHash.delete(samePayment.get(payload.entry) ?? payload.entry);
	}

	const entries = [...byHash.values()].map(entry =>
		entry.isExpense
			? {
					...entry,
					payer: whoIs(entry.payer),
					shares: Object.fromEntries(totalByPerson(splitEqually(entry.amount, entry.among).map(([person, share]) => [whoIs(person), share]))),
				}
			: entry,
	);
	return {
		entries,
		owners: Object.fromEntries(ownerOfName),
		lastPayments: [...lastPayments].map(([between, hash]) => {
			const [from, to] = JSON.parse(between);
			return { from, to, hash };
		}),
	};
}
