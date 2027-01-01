import { query } from '../__api.js';

/**
 * What a query of the tool gives, for as long as the component shows:
 * `const comments = await follow(context, 'comments', { item: props.item })`.
 * It waits for the first answer, and the component redraws each time
 * `comments.value` changes.
 */
export async function follow({ $el, $ref, $onBeforeUnmount }, name, input) {
	let gone = false;
	let stop = () => {};
	$onBeforeUnmount(() => {
		gone = true;
		stop();
	});

	let given;
	let shown;
	// A component redraws when one of its refs is given a value, which Framework7
	// cannot do until it has drawn it once: it may still be waiting for another
	// query.
	const show = () => {
		if (gone || !shown) return;
		if (!$el.value) return void requestAnimationFrame(show);
		shown.value = given;
	};
	await new Promise((resolve, reject) => {
		const onError = error => {
			console.error(error);
			reject(error);
		};
		stop = query(name, input, { onError }).subscribe(output => {
			given = output;
			show();
			resolve();
		});
		if (gone) stop();
	});
	shown = $ref(given);
	return shown;
}
