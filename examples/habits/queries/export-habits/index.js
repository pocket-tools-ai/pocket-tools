export function query(_input, ctx) {
	return { habits: ctx.query('all-habits').map(({ name, weekdays, weekdayChanges, isArchived, doneDays }) => ({ name, weekdays, weekdayChanges, archived: isArchived, doneDays })) };
}
