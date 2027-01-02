import { mutate } from './__api.js';
import { confirmDestructive, escaped, sayItWasNotSaved, write } from './lib/screens.js';

export const titleOf = ({ name }) => name || 'Sense nom';

// ---- What this person draws shows before it comes back through the query ----

// A line that went away as the finger lifts, even for a moment, would blink. So
// what is being written counts as done already, until the board has it or it fails.
// `{ board, stroke }` or `{ board, erased }`, with its `position` once it is written.
let notBackYet = [];
let allWritten = Promise.resolve();
let written = 0;

/** What `queries/board/` gives, with what is being written. */
export function withNotBackYet({ board, countOfMine }) {
	notBackYet = notBackYet.filter(({ position }) => position === undefined || position >= countOfMine);
	const ofThis = notBackYet.filter(one => one.board === board?.hash);
	if (ofThis.length === 0) return board;
	const erased = new Set(ofThis.flatMap(one => one.erased ?? []));
	const strokes = [...board.strokes, ...ofThis.flatMap(({ stroke }) => stroke ?? [])].filter(({ hash }) => !erased.has(hash));
	return { ...board, strokes, myActions: [...board.myActions, ...ofThis] };
}

function writeShowingIt(shown, writing, redraw) {
	notBackYet.push(shown);
	redraw();
	const done = writing.then(redraw, error => {
		notBackYet = notBackYet.filter(other => other !== shown);
		sayItWasNotSaved(error);
		redraw();
	});
	allWritten = Promise.all([allWritten, done]);
}

export function addStroke(board, stroke, redraw) {
	const shown = { board, stroke: { ...stroke, hash: `being-written-${++written}` } };
	const writing = mutate('add-stroke', { board, ...stroke }).then(({ hash, position }) => {
		shown.stroke = { ...shown.stroke, hash };
		shown.position = position;
	});
	writeShowingIt(shown, writing, redraw);
}

export async function eraseStrokes(board, findStrokes, redraw) {
	// Only what is written has a hash to be named by.
	await allWritten;
	const erased = findStrokes().map(({ hash }) => hash);
	if (erased.length === 0) return;
	const shown = { board, erased };
	writeShowingIt(shown, mutate('erase-strokes', { board, strokes: erased }).then(position => (shown.position = position)), redraw);
}

export const undoLast = board => write('undo', { board });

// ---- The board itself ----

export function askForName(app, board, typed = board.name) {
	const rename = async text => {
		const name = text.trim();
		if (!name || name === board.name) return;
		if (!(await write('rename-board', { board: board.hash, name }))) askForName(app, board, name);
	};
	const dialog = app.dialog.prompt('', 'Nom de la pissarra', rename);
	const input = dialog.el.querySelector('input');
	Object.assign(input, { value: typed, maxLength: 60 });
}

export const askToRemove = (board, onRemoved) =>
	confirmDestructive({
		title: 'Esborrar la pissarra?',
		text: `«${escaped(titleOf(board))}» desapareixerà per a tothom.`,
		action: 'Esborra',
		onConfirm: async () => {
			if (await write('remove-board', { board: board.hash })) onRemoved();
		},
	});
