// The text as Loro has it and as the page shows it. Between the two there is a
// delta, `[{ insert: 'Hola', attributes: { bold: true } }]`, in which what a line
// is goes on the line break that ends it: `{ insert: '\n', attributes: { line: 'todo' } }`.
const LINES = ['heading', 'bullet', 'todo', 'done'];
const TAGS = { bold: 'b', italic: 'i' };
const LINE_ELEMENTS = 'div, p, li, h1, h2, h3, h4, h5, h6, blockquote';

/** Letter by letter, with what each one is. */
export function charactersOf(delta) {
	const attributesAt = [];
	for (const { insert, attributes = {} } of delta) for (let i = 0; i < insert.length; i++) attributesAt.push(attributes);
	return { text: delta.map(({ insert }) => insert).join(''), attributesAt };
}

// ---- Page to delta ----

// Whatever a keyboard, a browser or its spelling corrector left there: only
// the text, bold, italic and what each line is are looked at.
function linesOnPage(root) {
	const lines = [];
	const lastLine = () => lines.at(-1) ?? startLine();
	function startLine(line) {
		lines.push({ line, runs: [], isOver: false });
		return lines.at(-1);
	}
	function addText(text, attributes) {
		const current = lastLine().isOver ? startLine() : lastLine();
		text.split('\n').forEach((part, i) => {
			const { runs } = i === 0 ? current : startLine(current.line);
			if (part) runs.push({ insert: part, attributes });
		});
	}
	function readInside(parent, attributes) {
		for (const node of parent.childNodes) {
			if (node.nodeType === Node.TEXT_NODE) addText(node.data, attributes);
			// The one a browser puts last in a line only holds it open.
			else if (node.nodeName === 'BR') node.nextSibling ? addText('\n', attributes) : addText('', attributes);
			else if (node.matches?.(LINE_ELEMENTS)) {
				startLine(LINES.find(line => line === node.dataset.line));
				readInside(node, {});
				lastLine().isOver = true;
			} else if (node.nodeType === Node.ELEMENT_NODE) {
				readInside(node, {
					...attributes,
					...(node.matches('b, strong') && { bold: true }),
					...(node.matches('i, em') && { italic: true }),
				});
			}
		}
	}
	readInside(root, {});
	return lines;
}

export const lengthOnPage = root =>
	linesOnPage(root).map(({ runs }) => charactersOf(runs).text).join('\n').length;

export function deltaOnPage(root) {
	const lines = linesOnPage(root);
	return lines.flatMap(({ line, runs }, i) => {
		// The last line has no break to say what it is, unless it is given one.
		const endsInBreak = i < lines.length - 1 || line;
		return endsInBreak ? [...runs, { insert: '\n', attributes: line ? { line } : {} }] : runs;
	});
}

// ---- Delta to page ----

function lineElement({ line, runs }) {
	const element = document.createElement('div');
	if (line) element.dataset.line = line;
	for (const { insert, attributes = {} } of runs) {
		let node = document.createTextNode(insert);
		for (const [style, tag] of Object.entries(TAGS)) {
			if (attributes[style] !== true) continue;
			const styled = document.createElement(tag);
			styled.append(node);
			node = styled;
		}
		element.append(node);
	}
	if (runs.length === 0) element.append(document.createElement('br'));
	return element;
}

function linesOf(delta) {
	const lines = [];
	let runs = [];
	for (const { insert, attributes } of delta) {
		insert.split('\n').forEach((part, i) => {
			if (i > 0) {
				lines.push({ line: LINES.find(line => line === attributes?.line), runs });
				runs = [];
			}
			if (part) runs.push({ insert: part, attributes });
		});
	}
	return [...lines, { runs }];
}

/**
 * Leaves the page as the delta says, touching only the lines that are not:
 * replacing one takes the caret out of it, and confuses a keyboard that is
 * writing there. Returns whether it touched any.
 */
export function drawLines(root, delta) {
	const wanted = linesOf(delta).map(lineElement);
	const shown = [...root.childNodes];
	const isSame = (i, j) => shown.at(i)?.isEqualNode(wanted.at(j));
	const most = Math.min(shown.length, wanted.length);
	let before = 0;
	while (before < most && isSame(before, before)) before++;
	let after = 0;
	while (after < most - before && isSame(-1 - after, -1 - after)) after++;
	if (before === shown.length && before === wanted.length) return false;
	const next = shown[shown.length - after] ?? null;
	shown.slice(before, shown.length - after).forEach(line => line.remove());
	for (const line of wanted.slice(before, wanted.length - after)) root.insertBefore(line, next);
	return true;
}
