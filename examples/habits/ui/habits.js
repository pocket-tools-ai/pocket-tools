import { query } from './__api.js';
import { today, weekdayOf } from './days.js';
import { write } from './lib/screens.js';

/** A weekday taken up today was not missed in the weeks before. */
export function isWeekdayPlanned(habit, weekday, onDay) {
	const change = habit.weekdayChanges.findLast(change => change.weekday === weekday && change.from <= onDay);
	return change ? change.planned : habit.weekdays.includes(weekday);
}

export const isPlannedOn = (habit, day) => isWeekdayPlanned(habit, weekdayOf(day), day);

// ---- Following them ----

let habits = [];
const redraws = new Set();
const redrawAll = () => redraws.forEach(redraw => redraw());

export const allHabits = () => habits;
export const habitWith = hash => habits.find(habit => habit.hash === hash);

await new Promise((resolve, reject) => {
	const onError = error => {
		console.error(error);
		reject(error);
	};
	query('all-habits', {}, { onError }).subscribe(given => {
		habits = given.map(habit => ({ ...habit, doneDays: new Set(habit.doneDays) }));
		redrawAll();
		resolve();
	});
});

// The day changes at midnight with the tool open too, or while the phone sleeps,
// when no timer runs.
let dayDrawn = today();
function redrawOnNewDay() {
	if (dayDrawn === today()) return;
	dayDrawn = today();
	redrawAll();
}
setInterval(redrawOnNewDay, 5000);
document.addEventListener('visibilitychange', redrawOnNewDay);

/** For a component that shows habits, or what day it is. */
export function redrawWithHabits({ $update, $onMounted, $onBeforeUnmount }) {
	$onMounted(() => redraws.add($update));
	$onBeforeUnmount(() => redraws.delete($update));
}

// ---- Changing them ----

const beingWritten = new Set();

/** Runs `mutation` on a habit, and resolves with whether it was written. The same change again, as a double tap asks, waits for the first and does nothing. */
export async function changeHabit({ hash }, mutation, changes) {
	const change = JSON.stringify([hash, mutation, changes]);
	if (beingWritten.has(change)) return false;
	beingWritten.add(change);
	const isWritten = await write(mutation, { habit: hash, ...changes });
	beingWritten.delete(change);
	return isWritten;
}

export const markOrUnmark = (habit, day) => changeHabit(habit, 'mark-day', { day, done: !habit.doneDays.has(day) });
