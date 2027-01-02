import { daysAfter, today, weekdayOf } from './days.js';
import { isPlannedOn } from './habits.js';

/**
 * How many days in a row it was done. Only a day it was planned for breaks them,
 * and today not until it is over; one done without being planned counts too.
 */
export function streaksOf(habit) {
	let current = 0;
	let best = 0;
	const [firstDone] = [...habit.doneDays].sort();
	for (let day = firstDone; day && day <= today(); day = daysAfter(day, 1)) {
		if (habit.doneDays.has(day)) best = Math.max(best, ++current);
		else if (day !== today() && isPlannedOn(habit, day)) current = 0;
	}
	return { current, best };
}

/** The last `count` weeks, from Monday, oldest first and this one last. */
export function lastWeeks(habit, count) {
	const thisMonday = daysAfter(today(), 1 - weekdayOf(today()));
	return Array.from({ length: count }, (_, index) => {
		const monday = daysAfter(thisMonday, 7 * (index - count + 1));
		const sunday = daysAfter(monday, 6);
		return { monday, daysDone: [...habit.doneDays].filter(day => day >= monday && day <= sunday).length };
	});
}

export const daysText = count => (count === 1 ? '1 dia' : `${count} dies`);
