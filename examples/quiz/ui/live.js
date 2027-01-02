import { get, onEphemeral, query, readOnly, sendEphemeral } from './__api.js';
import { myId } from './lib/profiles.js';

// Nothing here is kept: a game is what its host's device says about it, again
// and again, so what gets lost on the way is made up for by the next message.
// No two phones' clocks are compared: each measures how long ago it was told.
const SAY_EVERY_MS = 1000;
const GONE_AFTER_MS = 4000;

const topicOfGames = await get(query('topic-of-games'));
const send = (type, payload) => sendEphemeral(topicOfGames, type, payload).catch(console.warn);

// ---- What is heard of every game ----

const games = new Map();
const listeners = new Set();
const tellListeners = () => listeners.forEach(listener => listener());

/** Calls `onChange` when something is heard, and every second, since only time tells who has gone. */
export function followGames(onChange) {
	listeners.add(onChange);
	return () => listeners.delete(onChange);
}

export const gameWithId = id => games.get(id);
export const isHostSilent = ({ heardAt }) => performance.now() - heardAt > GONE_AFTER_MS;
export const hasEnded = ({ phase }) => phase === 'podium' || phase === 'stopped';
export const gamesOfOthersNow = () => [...games.values()].filter(game => game.host !== myId && !isHostSilent(game) && !hasEnded(game));

export const msSinceAsked = ({ askedAt }) => performance.now() - askedAt;

// Anyone who has the tool can send a message, and one may overtake another.
const isNews = (game, author, type, sequence) => author === game.host && sequence > (game.lastSequence[type] ?? 0);

// A message takes more or less to arrive. More than this, the host's phone was
// asleep and gives that time back.
const LONGEST_ON_ITS_WAY_MS = 1000;

function whenAsked(known, question) {
	const askedAt = performance.now() - question.elapsed;
	const isSame = question.number === known.question?.number && Math.abs(askedAt - known.askedAt) < LONGEST_ON_ITS_WAY_MS;
	return isSame ? known.askedAt : askedAt;
}

function hearGame(author, { game: id, sequence, ...said }) {
	// Its schema cannot say that these come with one.
	if ((said.phase === 'question' || said.phase === 'results') && !said.question) return;
	const known = games.get(id) ?? { id, host: author, players: new Map(), lastSequence: {} };
	if (!isNews(known, author, 'game', sequence)) return;
	games.set(id, {
		...known,
		// It has none before the first one and at the podium.
		question: undefined,
		...said,
		heardAt: performance.now(),
		askedAt: said.question ? whenAsked(known, said.question) : known.askedAt,
		lastSequence: { ...known.lastSequence, game: sequence },
	});
}

function hearPlayers(author, { game: id, sequence, question, players }) {
	const game = games.get(id);
	if (!game || !isNews(game, author, 'players', sequence)) return;
	game.lastSequence.players = sequence;
	for (const { player, ...score } of players) game.players.set(player, { ...score, question });
}

function hear({ author, type, payload }) {
	if (type === 'game') hearGame(author, payload);
	if (type === 'players') hearPlayers(author, payload);
	if (type === 'playing') hearPlayer(author, payload);
	tellListeners();
}

if (!readOnly) {
	onEphemeral(topicOfGames, hear);
	setInterval(tellListeners, SAY_EVERY_MS);
}

// ---- Playing ----

// Whoever leaves a game and comes back has already answered.
const latestAnswers = new Map();
export const latestAnswerIn = id => latestAnswers.get(id) ?? null;

/** Says that this person plays, until `stop`. What they answer is said again each time too. */
export function playIn(id) {
	const say = () => send('playing', { game: id, ...(latestAnswers.has(id) && { answered: latestAnswers.get(id) }) });
	const saying = setInterval(say, SAY_EVERY_MS);
	say();
	return {
		answer(question, answer, elapsed) {
			latestAnswers.set(id, { question, answer, elapsed: Math.round(elapsed) });
			say();
		},
		stop: () => clearInterval(saying),
	};
}

// ---- Hosting: this device decides ----

const TICK_MS = 200;
// Longer than this between two ticks, the phone was asleep.
const ASLEEP_MS = 3000;
// The last answers are still on their way when the time is up.
const LAST_ANSWERS_MS = 1000;
const MOST_PLAYERS = 100;
// A message takes 4 KB, and an id is long.
const PLAYERS_PER_MESSAGE = 25;
const MOST_POINTS = 1000;

let hosted = null;

const isHosting = id => hosted?.id === id;

/** The hash of the quiz, if this device hosts that game. */
export const quizHostedIn = id => (isHosting(id) ? hosted.quiz : null);

export function startHosting({ hash, title, questions }) {
	const now = performance.now();
	hosted = {
		id: Math.random().toString(36).slice(2),
		quiz: hash,
		title: title.trim(),
		// As they are now: they may be edited meanwhile.
		questions,
		phase: 'lobby',
		number: 0,
		askedAt: now,
		players: new Map(),
		answers: new Map(),
		sequence: 0,
		saidAt: now,
		tickedAt: now,
		ticking: setInterval(tick, TICK_MS),
	};
	sayHowItGoes();
	return hosted.id;
}

export function askNextQuestion() {
	if (hosted.phase !== 'lobby' && hosted.phase !== 'results') return;
	const isEnd = hosted.number === hosted.questions.length;
	if (isEnd) hosted.phase = 'podium';
	else Object.assign(hosted, { phase: 'question', number: hosted.number + 1, askedAt: performance.now(), answers: new Map() });
	sayHowItGoes();
}

export function stopHosting() {
	clearInterval(hosted.ticking);
	if (hosted.phase !== 'podium') {
		hosted.phase = 'stopped';
		sayHowItGoes();
	}
	hosted = null;
}

const questionNow = () => hosted.questions[hosted.number - 1];

function hearPlayer(author, { game, answered }) {
	if (!isHosting(game)) return;
	const isNew = !hosted.players.has(author);
	if (isNew && (hosted.players.size === MOST_PLAYERS || hosted.phase === 'podium')) return;
	if (isNew) hosted.players.set(author, { points: 0 });
	hosted.players.get(author).heardAt = performance.now();
	// The first answer is the one that counts.
	const isAnswer =
		hosted.phase === 'question' &&
		answered?.question === hosted.number &&
		answered.answer < questionNow().answers.length &&
		!hosted.answers.has(author);
	if (isAnswer)
		hosted.answers.set(author, { answer: answered.answer, elapsed: Math.min(answered.elapsed, questionNow().seconds * 1000) });
	if (isAnswer && haveAllAnswered()) endQuestion();
	else if (isAnswer || isNew) sayHowItGoes();
}

// Whoever has left is not waited for.
function haveAllAnswered() {
	const present = [...hosted.players].filter(([, { heardAt }]) => performance.now() - heardAt < GONE_AFTER_MS);
	return present.length > 0 && present.every(([player]) => hosted.answers.has(player));
}

function endQuestion() {
	const { right, seconds } = questionNow();
	// All the points for answering at once, and half of them at the last moment.
	const pointsFor = elapsed => Math.round(MOST_POINTS * (1 - elapsed / (seconds * 1000) / 2));
	for (const [id, player] of hosted.players) {
		const given = hosted.answers.get(id);
		player.gained = given?.answer === right ? pointsFor(given.elapsed) : 0;
		player.points += player.gained;
	}
	hosted.phase = 'results';
	sayHowItGoes();
}

function tick() {
	const now = performance.now();
	const slept = now - hosted.tickedAt;
	hosted.tickedAt = now;
	if (slept > ASLEEP_MS) {
		// Nobody was heard meanwhile: the question goes on from where it was.
		hosted.askedAt += slept;
		for (const player of hosted.players.values()) player.heardAt += slept;
	}
	const isTimeUp = () => now - hosted.askedAt > questionNow().seconds * 1000 + LAST_ANSWERS_MS;
	if (hosted.phase === 'question' && (isTimeUp() || haveAllAnswered())) endQuestion();
	else if (now - hosted.saidAt >= SAY_EVERY_MS) sayHowItGoes();
}

function questionAsSaid() {
	const { text, answers, seconds, right } = questionNow();
	const given = [...hosted.answers.values()];
	return {
		number: hosted.number,
		text,
		answers,
		seconds,
		elapsed: Math.round(performance.now() - hosted.askedAt),
		answered: given.length,
		...(hosted.phase === 'results' && { right, chosen: answers.map((_, index) => given.filter(({ answer }) => answer === index).length) }),
	};
}

function sayHowItGoes() {
	hosted.saidAt = performance.now();
	const say = (type, said) => {
		const payload = { game: hosted.id, sequence: ++hosted.sequence, ...said };
		send(type, payload);
		// What this device sends does not come back to it.
		hear({ author: myId, type, payload });
	};
	const { title, phase, questions, number } = hosted;
	say('game', {
		title,
		phase,
		questionCount: questions.length,
		...((phase === 'question' || phase === 'results') && { question: questionAsSaid() }),
	});
	const players = [...hosted.players].map(([player, { points, gained }]) => ({ player, points, gained }));
	for (let first = 0; first < players.length; first += PLAYERS_PER_MESSAGE)
		say('players', { question: number, players: players.slice(first, first + PLAYERS_PER_MESSAGE) });
}
