export function query(_input, ctx) {
	const { me, profiles } = ctx.query('everyone');
	const mine = ctx.query('debts').payments.filter(({ from, to }) => from === me || to === me);
	return {
		balances: mine.map(({ from, to, amount }) => ({
			name: profiles[from === me ? to : from].name || 'algú',
			amount: (from === me ? -amount : amount) / 100,
			currency: 'EUR',
		})),
	};
}
