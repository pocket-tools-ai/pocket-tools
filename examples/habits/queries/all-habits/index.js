// Usually one topic. Two devices that each started theirs make two, and both count.
export function query(_input, ctx) {
	return ctx.query('my-topics').flatMap(topic => habitsIn(topic, ctx));
}

function habitsIn(topic, ctx) {
	const habits = new Map();
	for (const { hash, type, payload } of ctx.operationsInOrder(topic)) {
		if (type === 'add-habit') {
			const { name, weekdays } = payload;
			habits.set(hash, { hash, topic, name: name.trim(), weekdays, weekdayChanges: [], isArchived: false, doneDays: new Set() });
		}
		if (type === 'remove-habit') habits.delete(payload.habit);
		const habit = habits.get(payload.habit);
		if (!habit) continue;
		habit.lastChange = hash;
		if (type === 'edit-habit') {
			const { name = habit.name, archived = habit.isArchived } = payload;
			Object.assign(habit, { name: name.trim(), isArchived: archived });
		}
		if (type === 'plan-weekday') habit.weekdayChanges.push({ weekday: payload.weekday, planned: payload.planned, from: payload.from });
		if (type === 'mark-day') {
			if (payload.done) habit.doneDays.add(payload.day);
			else habit.doneDays.delete(payload.day);
		}
	}
	return [...habits.values()].map(habit => ({ ...habit, doneDays: [...habit.doneDays].sort() }));
}
