export function query({ from, to }, ctx) {
	const habits = ctx.query('all-habits').map(({ hash, name, isArchived, doneDays }) => ({ id: hash, name, isArchived, days: doneDays.filter(day => day >= from && day <= to) }));
	// One given up still counts on the days it was done.
	return { habits: habits.filter(({ isArchived, days }) => !isArchived || days.length > 0).map(({ id, name, days }) => ({ id, name, days })) };
}
