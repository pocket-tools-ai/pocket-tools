// A mutation writes up to 1000.
const MOST_AT_ONCE = 900;

export function mutate({ original, next }, ctx) {
	if (!next && ctx.query('all-habits').length > 0) return null;
	try {
		return bringIn(original, next, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
		return null;
	}
}

function bringIn(original, { at = 0, habit, daysDone = 0 } = {}, ctx) {
	const { habits } = ctx.queryTool('export-habits', {}, { tool: original });
	if (habits.length === 0) return null;
	const topic = ctx.query('my-topics')[0] ?? ctx.createSpace('habits');
	let left = MOST_AT_ONCE;
	const write = (type, payload) => {
		left--;
		return ctx.createOperation(topic, type, payload).hash;
	};
	for (; at < habits.length; at++) {
		const { name, weekdays, weekdayChanges, archived, doneDays } = habits[at];
		if (!habit) {
			if (left < weekdayChanges.length + 2) return { at };
			habit = write('add-habit', { name, weekdays });
			for (const change of weekdayChanges) write('plan-weekday', { habit, ...change });
			if (archived) write('edit-habit', { habit, archived });
		}
		while (daysDone < doneDays.length) {
			if (left === 0) return { at, habit, daysDone };
			write('mark-day', { habit, day: doneDays[daysDone++], done: true });
		}
		[habit, daysDone] = [undefined, 0];
	}
	return null;
}
