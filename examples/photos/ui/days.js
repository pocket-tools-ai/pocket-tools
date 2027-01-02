// When a photo was taken is text, `2026-03-14T10:22:05`, as the clock where it
// was taken said: it sorts and compares as it is, and no time zone moves it.
// A Date is only for the screen.

const timeTextOf = date => {
	const [month, day, hours, minutes, seconds] = [date.getMonth() + 1, date.getDate(), date.getHours(), date.getMinutes(), date.getSeconds()].map(part =>
		String(part).padStart(2, '0'),
	);
	return `${date.getFullYear()}-${month}-${day}T${hours}:${minutes}:${seconds}`;
};

export const dayOf = taken => taken.slice(0, 10);

const daysAgo = count => {
	const date = new Date();
	date.setDate(date.getDate() - count);
	return dayOf(timeTextOf(date));
};

const capitalized = text => text[0].toUpperCase() + text.slice(1);

export function shownDay(taken) {
	const day = dayOf(taken);
	if (day === daysAgo(0)) return 'Avui';
	if (day === daysAgo(1)) return 'Ahir';
	const isThisYear = day.slice(0, 4) === daysAgo(0).slice(0, 4);
	return capitalized(
		new Date(taken).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long', ...(!isThisYear && { year: 'numeric' }) }),
	);
}

export const shownMoment = taken => `${shownDay(taken)}, ${taken.slice(11, 16)}`;

// What a camera writes at the start of a photo, as text: `2026:03:14 10:22:05`.
const CAMERA_DATES = /(?:19|20)\d\d:(?:0[1-9]|1[0-2]):(?:0[1-9]|[12]\d|3[01]) (?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d/g;
const WHERE_CAMERAS_WRITE = 128 * 1024;

/** When the photo was taken, or when its file was last changed if the camera did not say. */
export async function takenAt(file) {
	const beginning = new TextDecoder('latin1').decode(await file.slice(0, WHERE_CAMERAS_WRITE).arrayBuffer());
	// The later ones are of when it was edited.
	const [first] = (beginning.match(CAMERA_DATES) ?? []).sort();
	if (!first) return timeTextOf(new Date(file.lastModified));
	const [day, time] = first.split(' ');
	return `${day.replaceAll(':', '-')}T${time}`;
}
