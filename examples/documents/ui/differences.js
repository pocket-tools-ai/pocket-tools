// Tells Loro only what is different from what it has, so that what others write
// meanwhile stays.
import { charactersOf } from './lines.js';

const isFirstHalfOfACharacter = code => code >= 0xd800 && code <= 0xdbff;

// What was written ends at the caret, which tells where it goes when it is the
// same as what is beside it.
function replaceText(text, wanted, caretPosition) {
	const now = text.toString();
	const most = Math.min(now.length, wanted.length);
	let before = 0;
	let after = 0;
	const growAfter = limit => {
		while (after < limit && now.at(-1 - after) === wanted.at(-1 - after)) after++;
	};
	growAfter(Math.min(most, wanted.length - caretPosition));
	while (before < most - after && now[before] === wanted[before]) before++;
	growAfter(most - before);
	if (isFirstHalfOfACharacter(now.charCodeAt(before - 1))) before--;
	if (isFirstHalfOfACharacter(now.charCodeAt(now.length - after - 1))) after--;
	if (now.length > before + after) text.delete(before, now.length - before - after);
	if (wanted.length > before + after) text.insert(before, wanted.slice(before, wanted.length - after));
	return now !== wanted;
}

function replaceAttribute(text, attribute, wanted) {
	const { attributesAt } = charactersOf(text.toDelta());
	const isRight = i => (attributesAt[i][attribute] ?? undefined) === wanted[i][attribute];
	let isChanged = false;
	for (let from = 0; from < wanted.length; from++) {
		if (isRight(from)) continue;
		const value = wanted[from][attribute];
		let end = from + 1;
		while (end < wanted.length && !isRight(end) && wanted[end][attribute] === value) end++;
		if (value === undefined) text.unmark({ start: from, end }, attribute);
		else text.mark({ start: from, end }, attribute, value);
		isChanged = true;
		from = end - 1;
	}
	return isChanged;
}

/** Makes Loro's `text` be as `delta` says. Returns whether anything was different. */
export function makeTextBe(text, delta, caretPosition) {
	const wanted = charactersOf(delta);
	const isTextChanged = replaceText(text, wanted.text, caretPosition);
	const areChanged = ['bold', 'italic', 'line'].map(attribute => replaceAttribute(text, attribute, wanted.attributesAt));
	return isTextChanged || areChanged.includes(true);
}
