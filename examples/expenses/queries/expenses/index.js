export function query({ from, to }, ctx) {
	const { me, profiles } = ctx.query('everyone');
	const inDays = ctx.query('ledger').entries.filter(({ isExpense, day }) => isExpense && day >= from && day <= to);
	return {
		expenses: inDays.map(({ hash, title, day, amount, shares, payer }) => ({
			id: hash,
			title: title.trim(),
			day,
			amount: amount / 100,
			currency: 'EUR',
			share: (shares[me] ?? 0) / 100,
			paid_by: profiles[payer].name || 'algú',
			by_the_person: payer === me,
		})),
	};
}
