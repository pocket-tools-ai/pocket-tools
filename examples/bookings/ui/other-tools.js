import { get, query } from './__api.js';

/** What the person has during a slot in their other tools, each with the tool it came from in `from`. */
export async function myEventsDuring(day, { startsAt, endsAt }) {
	try {
		return await get(query('my-events-during', { day, startsAt, endsAt }));
	} catch (error) {
		// It is only a warning: without it, booking goes on.
		console.warn(error);
		return [];
	}
}
