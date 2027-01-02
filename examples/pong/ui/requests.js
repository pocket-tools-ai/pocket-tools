import { onEphemeral, sendEphemeral } from './__api.js';

// Whoever asks to play says so again and again for as long as they wait: once
// they leave there is nothing to accept, and one message lost does not matter.
const ASK_EVERY_MS = 1000;
const GONE_AFTER_MS = 3500;

const answers = new Map();
let personAsked = null;

const send = (topicId, type, payload) => sendEphemeral(topicId, type, payload).catch(console.warn);

/** Asks someone to play now, until they answer or what it gives is called. */
export function askToPlay(topicId, person, onAnswer) {
	personAsked = person;
	const ask = () => send(topicId, 'asking', {});
	const stop = () => {
		clearInterval(asking);
		stopHearing();
		if (personAsked === person) personAsked = null;
	};
	const stopHearing = onEphemeral(topicId, ({ author, type, payload }) => {
		if (author !== person || (type !== 'asking' && type !== 'answer')) return;
		// Both asked each other: that is a yes.
		if (type === 'asking') answers.set(person, true);
		stop();
		onAnswer(type === 'asking' || payload.accepts);
	});
	const asking = setInterval(ask, ASK_EVERY_MS);
	ask();
	return stop;
}

export function answerRequest(topicId, person, accepts) {
	answers.set(person, accepts);
	send(topicId, 'answer', { accepts });
}

/** Calls `onAsked` while someone asks and has no answer yet, and `onGone` once they stop. */
export function followRequests(topicId, person, { onAsked, onGone }) {
	let silence;
	return onEphemeral(topicId, ({ author, type }) => {
		if (author !== person || type !== 'asking') return;
		clearTimeout(silence);
		silence = setTimeout(() => {
			answers.delete(person);
			onGone();
		}, GONE_AFTER_MS);
		if (personAsked === person) answers.set(person, true);
		if (answers.has(person)) send(topicId, 'answer', { accepts: answers.get(person) });
		else onAsked();
	});
}
