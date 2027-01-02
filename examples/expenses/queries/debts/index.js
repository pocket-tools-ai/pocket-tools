export function query(_input, ctx) {
	const { entries, lastPayments } = ctx.query('ledger');
	const balances = balancesOf(entries);
	const lastBetween = (from, to) => lastPayments.find(last => last.from === from && last.to === to)?.hash;
	const payments = fewestPayments(balances).map(payment => {
		const after = lastBetween(payment.from, payment.to);
		return { ...payment, ...(after && { after }) };
	});
	return { balances: Object.fromEntries(balances), payments };
}

function totalByPerson(amounts) {
	const totals = new Map();
	for (const [person, amount] of amounts) totals.set(person, (totals.get(person) ?? 0) + amount);
	return totals;
}

/** What each person is owed, or owes if it is negative. It adds up to zero. */
const balancesOf = entries =>
	totalByPerson(
		entries.flatMap(entry =>
			entry.isExpense
				? [[entry.payer, entry.amount], ...Object.entries(entry.shares).map(([person, share]) => [person, -share])]
				: [[entry.from, entry.amount], [entry.to, -entry.amount]],
		),
	);

/** The fewest payments that leave everyone even: `{ from, to, amount }`. */
function fewestPayments(balances) {
	const uneven = [...balances].filter(([, balance]) => balance !== 0).sort(([a], [b]) => (a < b ? -1 : 1));
	return groupsEvenAmongThemselves(uneven).flatMap(paymentsWithin);
}

// A group settles with one payment fewer than people in it, so the more groups
// the better. Finding the most looks at every set of people, twice as many with
// each one more: past twelve, one group is good enough.
function groupsEvenAmongThemselves(people) {
	if (people.length === 0) return [];
	if (people.length > 12) return [people];
	// A set of people is a number, with a bit for each.
	const everyone = 2 ** people.length - 1;
	const sum = [0];
	const mostGroups = [0];
	const without = (set, index) => set ^ (1 << index);
	const membersOf = set => people.map((_, index) => index).filter(index => set & (1 << index));
	const closesGroup = set => (sum[set] === 0 ? 1 : 0);
	for (let set = 1; set <= everyone; set++) {
		const members = membersOf(set);
		sum[set] = sum[without(set, members[0])] + people[members[0]][1];
		mostGroups[set] = closesGroup(set) + Math.max(...members.map(index => mostGroups[without(set, index)]));
	}
	const groups = [];
	for (let set = everyone; set > 0; ) {
		if (closesGroup(set)) groups.push([]);
		const next = membersOf(set).find(index => mostGroups[without(set, index)] === mostGroups[set] - closesGroup(set));
		groups.at(-1).push(people[next]);
		set = without(set, next);
	}
	return groups;
}

function paymentsWithin(group) {
	const largestFirst = (a, b) => b.left - a.left;
	const owing = group.filter(([, balance]) => balance < 0).map(([person, balance]) => ({ person, left: -balance })).sort(largestFirst);
	const owed = group.filter(([, balance]) => balance > 0).map(([person, balance]) => ({ person, left: balance })).sort(largestFirst);
	const payments = [];
	while (owing.length > 0) {
		const amount = Math.min(owing[0].left, owed[0].left);
		payments.push({ from: owing[0].person, to: owed[0].person, amount });
		for (const side of [owing, owed]) {
			side[0].left -= amount;
			if (side[0].left === 0) side.shift();
		}
	}
	return payments;
}
