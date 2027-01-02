/**
 * A name changed where it is read. Touching it is enough, and leaving it or
 * Enter saves it. `field` is a selector of its `textarea`, and `saveName`
 * resolves with whether it could be saved.
 *
 * It is filled here and not as it is drawn, so that no redraw writes over
 * what is being typed.
 */
export function editableName({ $f7, $el, $on, $onMounted, $onUpdated }, { field: selector, nameNow, saveName }) {
	const field = () => $el.value?.[0]?.querySelector(selector);
	// Pasted, it may come in several lines.
	const typedIn = ({ value }) => value.trim().replace(/\s+/g, ' ');
	let isUnsaved = false;
	let beingSaved = null;

	const showName = () => {
		if (!field() || nameNow() === undefined) return;
		if (!isUnsaved && field().value !== nameNow()) field().value = nameNow();
		$f7.input.resizeTextarea(field());
	};
	$onMounted(showName);
	$onUpdated(showName);

	const saveTyped = async () => {
		if (!field() || nameNow() === undefined || !isUnsaved) return;
		const input = field();
		const name = typedIn(input);
		if (name === beingSaved) return;
		if (!name || name === nameNow()) {
			isUnsaved = false;
			return showName();
		}
		beingSaved = name;
		const isSaved = await saveName(name);
		beingSaved = null;
		if (isSaved && typedIn(input) === name) {
			isUnsaved = false;
			showName();
		}
	};
	// Going back may take the field away before it loses the focus.
	$on('pageBeforeOut', saveTyped);

	return {
		rememberTyped: () => (isUnsaved = true),
		saveTyped,
		saveOnEnter: event => {
			if (event.key !== 'Enter' || event.isComposing) return;
			event.preventDefault();
			event.target.blur();
		},
	};
}
