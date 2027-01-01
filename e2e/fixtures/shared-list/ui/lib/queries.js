import { query } from '../__api.js';

/**
 * What a query of the tool gives, for as long as the component shows:
 * `const week = await follow(context, 'week', { from })`. It waits for the first
 * answer, and the component redraws each time `week.value` changes.
 */
export function follow({ $ref, $onBeforeUnmount }, name, input) {
	const shown = $ref(undefined);
	return new Promise((resolve, reject) => {
		const onError = error => {
			console.error(error);
			reject(error);
		};
		const stop = query(name, input, { onError }).subscribe(output => {
			shown.value = output;
			resolve(shown);
		});
		$onBeforeUnmount(stop);
	});
}
