import { amountText } from './amounts.js';
import { plainText } from './recipes.js';

const IN_SMALLER_UNITS = { kg: ['g', 1000], l: ['ml', 1000], dl: ['ml', 100], cl: ['ml', 10] };
const SHORT_UNITS = { gram: 'g', grams: 'g', quilo: 'kg', quilos: 'kg', kilo: 'kg', kilos: 'kg', litre: 'l', litres: 'l' };

function inSmallerUnits({ quantity, unit = '' }) {
	const short = SHORT_UNITS[plainText(unit)] ?? plainText(unit);
	const [smaller, times] = IN_SMALLER_UNITS[short] ?? [short, 1];
	return { quantity: quantity * times, unit: smaller };
}

const PLURALS = [
	[/ca$/, 'ques'],
	[/ça$/, 'ces'],
	[/ga$/, 'gues'],
	[/ja$/, 'ges'],
	[/a$/, 'es'],
	[/([àèéíòóú])$/, '$1ns'],
	[/x$/, 'xos'],
	[/$/, 's'],
];
function pluralOf(word) {
	const [ending, plural] = PLURALS.find(([ending]) => ending.test(word));
	return word.replace(ending, plural);
}

const isSameWord = (one, other) =>
	[[one, other], [pluralOf(one), other], [one, pluralOf(other)]].some(([a, b]) => plainText(a) === plainText(b));

// "Ous" is "Ou", and "Taronges", "Taronja". Nothing looser: coconut milk is not milk.
function isSameThing(one, other) {
	const [words, otherWords] = [one, other].map(name => name.normalize('NFC').toLowerCase().trim().split(/\s+/));
	return words.length === otherWords.length && words.every((word, index) => isSameWord(word, otherWords[index]));
}

/** How much there is of an ingredient, and whether it is enough: `null` if there is none. */
export function atHomeOf(ingredient, items) {
	const found = items.filter(({ name }) => isSameThing(name, ingredient.name));
	if (found.length === 0) return null;
	const needed = inSmallerUnits(ingredient);
	const alike = found.map(inSmallerUnits).filter(({ unit }) => unit === needed.unit);
	const total = alike.reduce((sum, { quantity }) => sum + quantity, 0);
	// Spoonfuls cannot be compared with a bottle: there is some, and how much is said.
	const isEnough = ingredient.quantity === undefined || alike.length === 0 || total >= needed.quantity;
	return { text: found.map(amountText).join(' + '), isEnough };
}
