/**
 * For fields that are changed where they are read, each with its `name`.
 * `savedText(name)` is what one says when nobody is typing in it, `undefined` if it is
 * gone, and `save(name, text)` writes what was typed, once left: never nothing in
 * one that is `required`. They are filled
 * here and not as they are drawn, so that no redraw writes over what is being
 * typed, which stays if it could not be saved.
 */
export function editInPlace({ $el, $f7, $on, $onMounted, $onUpdated }, { savedText, save }) {
	const unsaved = new Set();
	const beingSaved = new Map();
	const fields = () => [...($el.value?.[0]?.querySelectorAll('[name]') ?? [])];

	const fill = () => {
		for (const field of fields()) {
			const text = savedText(field.name);
			if (text !== undefined && !unsaved.has(field.name) && field.value !== text) field.value = text;
			if (field.matches('textarea')) $f7.input.resizeTextarea(field);
		}
	};
	$onMounted(fill);
	$onUpdated(fill);

	const stopEditing = field => {
		unsaved.delete(field.name);
		fill();
	};

	// What Enter ends has one line, though pasted it may come in several.
	const isOneLine = field => field.enterKeyHint === 'done';
	const textOf = field => (isOneLine(field) ? field.value.trim().replace(/\s+/g, ' ') : field.value.trim());

	const saveField = async field => {
		const { name } = field;
		if (!unsaved.has(name) || savedText(name) === undefined) return;
		const text = textOf(field);
		if (text === beingSaved.get(name)) return;
		const isWrong = !field.validity.valid || (!text && field.required);
		const isAsItWas = text === savedText(name) && !beingSaved.has(name);
		if (isWrong || isAsItWas) return stopEditing(field);
		beingSaved.set(name, text);
		const isSaved = await save(name, text);
		if (beingSaved.get(name) === text) beingSaved.delete(name);
		if (!isSaved || textOf(field) !== text) return;
		// What it is about may not have it yet: from here on, what comes back fills it.
		unsaved.delete(name);
		field.value = text;
	};

	// Going back may take a field away before it says it has changed.
	$on('pageBeforeOut', () => fields().forEach(saveField));

	return {
		rememberTyped: ({ target }) => unsaved.add(target.name),
		saveOnChange: ({ target }) => saveField(target),
		leaveOnEnter: event => {
			if (event.key !== 'Enter' || event.isComposing) return;
			event.preventDefault();
			event.target.blur();
		},
	};
}
