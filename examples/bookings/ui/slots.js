import { today } from './days.js';

const END_OF_DAY = 24 * 60;

export function minutesOf(time) {
	const [hours, minutes] = time.split(':').map(Number);
	return hours * 60 + minutes;
}

const timeOf = minutes => [Math.floor(minutes / 60) % 24, minutes % 60].map(part => String(part).padStart(2, '0')).join(':');

// Closing at 00:00 is at the end of the day.
export const closingMinutes = closes => minutesOf(closes) || END_OF_DAY;

// Never cut in two lines: one could end after the dash, were it not joined.
export const timesText = (start, end) => `${start}\u00a0–\u2060\u00a0${end}`;

export function slotAt({ slotMinutes }, start) {
	const startsAt = minutesOf(start);
	const endsAt = startsAt + slotMinutes;
	return { start, startsAt, endsAt, times: timesText(start, timeOf(endsAt)) };
}

/** Those of a day, all as long: what is left before closing is no slot. */
export function slotsOf(thing) {
	const slots = [];
	const closesAt = closingMinutes(thing.closes);
	for (let startsAt = minutesOf(thing.opens); startsAt + thing.slotMinutes <= closesAt; startsAt += thing.slotMinutes)
		slots.push(slotAt(thing, timeOf(startsAt)));
	return slots;
}

/** One that has begun can still be booked, until it ends. */
export function isOver(day, { endsAt }) {
	const now = new Date();
	return day < today() || (day === today() && endsAt <= now.getHours() * 60 + now.getMinutes());
}
