import { clonedFrom, mutate, readOnly } from '../__api.js';
import { toast } from './screens.js';

/**
 * A clone starts empty. The first times whoever cloned it opens it, this runs
 * `mutations/bring-in/`, which asks the tool it was cloned from for what it
 * has: the app asks the person whether to let it. Nothing happens if there is
 * something here already, or to whoever was invited to the tool.
 *
 * A mutation writes up to 1000 operations. One that may need more writes some,
 * and gives the `next` to go on from.
 */
export async function bringInFromTheOriginal() {
	const original = readOnly ? null : await clonedFrom();
	if (!original) return;
	try {
		let next;
		do next = await mutate('bring-in', { original, ...(next && { next }) });
		while (next);
	} catch (error) {
		console.warn(error);
		toast('No s’han pogut portar les dades de l’altra eina');
	}
}
