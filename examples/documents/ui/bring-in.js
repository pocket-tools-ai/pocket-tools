import { clonedFrom, get, mutate, query, readOnly } from './__api.js';
import { toast } from './lib/screens.js';
import { textWrittenAgain } from './shared-text.js';

/**
 * A clone starts empty. The first times whoever cloned it opens it, it asks the
 * tool it was cloned from for its documents: the app asks the person whether to
 * let it. Nothing happens if there is something here already, or to whoever was
 * invited to the tool.
 */
export async function bringInFromTheOriginal() {
	const original = readOnly ? null : await clonedFrom();
	if (!original || (await get(query('all-documents'))).length > 0) return;
	try {
		for (let from = 0; from !== undefined; ) {
			const given = await get(query('in-the-original', { original, from }));
			if (!given) return;
			// Written again as it is now: what was deleted and who wrote each thing stay behind.
			for (const { title, updates } of given.documents) await mutate('bring-in', { title, ...(await textWrittenAgain(updates)) });
			from = given.next;
		}
	} catch (error) {
		console.warn(error);
		toast('No s’han pogut portar les dades de l’altra eina');
	}
}
