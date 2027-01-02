import { myId, nameOf } from './lib/profiles.js';
import { shownMoney } from './money.js';

// `people` is what `queries/everyone/` gives. A person is an id, or `name:Pere`
// for whoever takes part without the tool.

export const personByName = name => `name:${name}`;
export const nameWithoutTool = person => (person.startsWith('name:') ? person.slice(5) : null);

/** Their ids, this person's first. */
export function inOrder({ profiles }) {
	const isMe = person => person === myId;
	const byName = (a, b) => profiles[a].name.localeCompare(profiles[b].name) || (a < b ? -1 : 1);
	return Object.keys(profiles).sort((a, b) => isMe(b) - isMe(a) || byName(a, b));
}

const shownName = (people, person) => nameWithoutTool(person) ?? nameOf(people, person);

// Kept together, so that no line ends in "a".
const toWhom = (people, person) => `a\u00a0${shownName(people, person)}`;

export const nameInList = (people, person) => (person === myId ? 'Tu' : shownName(people, person));

export const whoPaid = (people, payer) => (payer === myId ? 'Has pagat tu' : `Ha pagat ${shownName(people, payer)}`);

export function whatWasPaid(people, { from, to }) {
	if (from === myId) return `Has pagat ${toWhom(people, to)}`;
	if (to === myId) return `${shownName(people, from)} t’ha pagat`;
	return `${shownName(people, from)} ha pagat ${toWhom(people, to)}`;
}

export function whatIsOwed(people, { from, to, amount }) {
	const money = shownMoney(amount);
	if (from === myId) return `Has de pagar ${money} ${toWhom(people, to)}`;
	if (to === myId) return `${shownName(people, from)} t’ha de pagar ${money}`;
	return `${shownName(people, from)} ha de pagar ${money} ${toWhom(people, to)}`;
}
