// Where the others are writing, with their name, over the text.
const STILL_THERE_EVERY = 10_000;
const GONE_AFTER = 25_000;

function colorOf(person) {
	let hue = 0;
	for (const character of person) hue = (hue * 31 + character.charCodeAt()) % 360;
	return `hsl(${hue} 65% 38%)`;
}

export function showCarets({ layer, sharedText, editor, nameOf }) {
	const positions = new Map();

	function caretOf(person, position) {
		const [node, offset] = editor.pointAt(position);
		const range = document.createRange();
		range.setStart(node, offset);
		// A line with nothing in it has no letters to measure.
		const place = range.getClientRects()[0] ?? (node.nodeType === Node.ELEMENT_NODE ? node : node.parentElement).getBoundingClientRect();
		const around = layer.getBoundingClientRect();
		const caret = document.createElement('div');
		caret.className = 'caret';
		caret.style.cssText = `left: ${place.left - around.left}px; top: ${place.top - around.top}px; height: ${place.height}px; --color: ${colorOf(person)}`;
		caret.append(Object.assign(document.createElement('span'), { textContent: nameOf(person) }));
		return caret;
	}

	function draw() {
		const carets = [...positions].map(([person, { positionNow }]) => [person, positionNow()]).filter(([, position]) => position !== null);
		layer.replaceChildren(...carets.map(([person, position]) => caretOf(person, position)));
	}

	function forget(person) {
		clearTimeout(positions.get(person)?.timer);
		positions.delete(person);
	}

	const stopHearing = sharedText.whenOthersType((person, positionNow) => {
		forget(person);
		if (positionNow) positions.set(person, { positionNow, timer: setTimeout(() => (forget(person), draw()), GONE_AFTER) });
		draw();
	});
	const saying = setInterval(() => sharedText.showMyCaretAgain(), STILL_THERE_EVERY);
	window.addEventListener('resize', draw);

	return {
		draw,
		stop() {
			stopHearing();
			clearInterval(saying);
			window.removeEventListener('resize', draw);
			[...positions.keys()].forEach(forget);
		},
	};
}
