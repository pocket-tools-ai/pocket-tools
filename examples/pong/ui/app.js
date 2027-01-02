import { get, manifest, offerApp, onEphemeral, query, readOnly, sendEphemeral } from './__api.js';
import { PADDLE, paint, serve, step } from './court.js';
import { avatarOf, introduceMyself, myId, nameOf, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, escaped, firstNavbarClass, navbarClass, startApp, write } from './lib/screens.js';
import { answerRequest, askToPlay, followRequests } from './requests.js';

const { name } = await manifest();
document.title = name;

const topicOfPresence = await get(query('topic-of-presence'));

// ---- What two people have played ----

// Followed by the first page, which stays under every other.
const matchesWith = new Map();

/** What this person and another have played: `now` is the last match, going on or over. */
function historyIn({ matches }, other) {
	const wonBy = person => matches.filter(({ winner }) => winner === person).length;
	return { matches, now: matches.at(-1) ?? null, mine: wonBy(myId), theirs: wonBy(other) };
}

const historyWith = other => historyIn(matchesWith.get(other)?.value ?? { matches: [] }, other);

// Whoever looks sees their own points first.
const pointsText = ({ guest, points }) => (guest === myId ? `${points.guest} – ${points.host}` : `${points.host} – ${points.guest}`);

// ---- Who has it open now ----

const SAY_EVERY_MS = 4000;
const LEFT_AFTER_MS = 10_000;

const lastHeard = new Map();
const presenceListeners = new Set();
const isHere = person => performance.now() - (lastHeard.get(person) ?? -Infinity) < LEFT_AFTER_MS;

if (!readOnly) {
	const tellListeners = () => presenceListeners.forEach(listener => listener());
	onEphemeral(topicOfPresence, ({ author }) => {
		lastHeard.set(author, performance.now());
		tellListeners();
	});
	setInterval(() => {
		if (!document.hidden) sendEphemeral(topicOfPresence, 'here', {}).catch(console.warn);
		// Whoever went says nothing: it is time that tells.
		tellListeners();
	}, SAY_EVERY_MS);
	sendEphemeral(topicOfPresence, 'here', {}).catch(console.warn);
}

// ---- The players, those who are here first ----

const lastPlayed = ({ now }) => now?.last.timestamp ?? 0;
const othersIn = ({ profiles }) => Object.keys(profiles).filter(person => person !== myId);

async function Players(props, context) {
	const { $h, $ref, $theme, $onMounted, $onBeforeUnmount, $onUpdated, $update } = context;
	const people = await follow(context, 'people');
	const followed = new Set();
	const presenceSeen = $ref(0);
	const presenceChanged = () => presenceSeen.value++;
	$onMounted(() => presenceListeners.add(presenceChanged));
	$onBeforeUnmount(() => presenceListeners.delete(presenceChanged));

	// Whoever only looks plays with nobody.
	const followNewPeople = async () => {
		const newPeople = readOnly ? [] : othersIn(people.value).filter(person => !followed.has(person));
		newPeople.forEach(person => followed.add(person));
		await Promise.all(
			newPeople.map(async person => {
				const played = await follow(context, 'matches-with', { other: person });
				matchesWith.set(person, played);
				const topicId = played.value.topic;
				followRequests(topicId, person, {
					onAsked: () => showRequest(person, topicId, people.value),
					onGone: () => hideRequest(person),
				});
			}),
		);
		return newPeople.length > 0;
	};
	await followNewPeople();
	$onUpdated(async () => {
		if (await followNewPeople()) $update();
	});

	const row = ({ person, history }) => {
		const inside = $h`
			<div class="item-media">${avatarOf($h, people.value, person)}</div>
			<div class="item-inner">
				<div class="item-title">
					${nameOf(people.value, person)}
					${history.now && !history.now.over && $h`<div class="item-footer">Partida a mitges, ${pointsText(history.now)}</div>`}
				</div>
				${history.now && $h`<div class="item-after">${history.mine} – ${history.theirs}</div>`}
			</div>`;
		return $h`
			<li key=${person}>
				${readOnly ? $h`<a href="#" class="item-link item-content player-row" @click.prevent=${offerApp}>${inside}</a>` : $h`<a href=${`/ask/${person}/`} class="item-link item-content player-row">${inside}</a>`}
			</li>`;
	};

	const group = (id, title, players) =>
		players.length > 0 &&
		$h`<div key=${id} id=${id}>
			<div class="block-title">${title}</div>
			<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul>${players.map(row)}</ul></div>
		</div>`;

	return () => {
		const players = othersIn(people.value)
			.map(person => ({ person, history: historyWith(person) }))
			.sort((one, other) => lastPlayed(other.history) - lastPlayed(one.history));
		return $h`
		<div class="page" data-name="players">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			<div class="page-content">
				${readOnly
					? group('players', 'Jugadors', players)
					: [
							group('here', 'Ara hi són', players.filter(({ person }) => isHere(person))),
							group('away', 'Ara no hi són', players.filter(({ person }) => !isHere(person))),
						]}
				${players.length === 0 &&
				emptyScreen($h, { id: 'empty', iosIcon: 'person_2', mdIcon: 'group', text: 'Encara no hi ha ningú més. Comparteix l’eina amb qui vulguis jugar, i sortirà aquí quan l’obri.' })}
			</div>
		</div>`;
	};
}

// ---- Asking someone to play, who must be there too ----

let shownRequest = null;
let liveOpponent = null;

function goPlayWith(person) {
	const { router } = app.views.main;
	router.navigate(`/with/${person}/`, { reloadCurrent: router.currentRoute.path !== '/' });
}

function showRequest(person, topicId, people) {
	if (liveOpponent) return answerRequest(topicId, person, liveOpponent === person);
	// They ask again in a second, so another one waits for this one's answer.
	if (shownRequest) return;
	const answer = accepts => {
		shownRequest = null;
		answerRequest(topicId, person, accepts);
		if (accepts) goPlayWith(person);
	};
	const dialog = app.dialog.create({
		title: `${escaped(nameOf(people, person))} vol jugar`,
		buttons: [
			{ text: 'Ara no', onClick: () => answer(false) },
			{ text: 'Juga', strong: true, onClick: () => answer(true) },
		],
	});
	shownRequest = { person, dialog };
	dialog.open();
}

function hideRequest(person) {
	if (shownRequest?.person !== person) return;
	shownRequest.dialog.close();
	shownRequest = null;
}

async function Ask(props, context) {
	const { $h, $f7router, $on, $ref, $onMounted, $onBeforeUnmount } = context;
	const other = props.player;
	const people = await follow(context, 'people');
	const { topic: topicId } = await get(query('matches-with', { other }));
	const isDeclined = $ref(false);
	const presenceSeen = $ref(0);
	const presenceChanged = () => presenceSeen.value++;
	let hasLeft = false;
	let stopAsking = () => {};

	const play = async () => {
		const { now } = historyWith(other);
		if (now && !now.over) return goPlayWith(other);
		if (await write('start', { other })) goPlayWith(other);
		else $f7router.back();
	};

	$onMounted(() => presenceListeners.add(presenceChanged));
	// An answer can come at once, and the router drops a move asked for while
	// this page is still coming in.
	$on('pageAfterIn', async () => {
		if (!(await introduceMyself())) return hasLeft || $f7router.back();
		if (hasLeft) return;
		stopAsking = askToPlay(topicId, other, accepts => (accepts ? play() : (isDeclined.value = true)));
		// What notifies whoever does not have it open.
		await write('ask', { other });
	});
	$onBeforeUnmount(() => {
		hasLeft = true;
		stopAsking();
		presenceListeners.delete(presenceChanged);
	});

	return () => {
		const theirName = nameOf(people.value, other);
		return $h`
		<div class="page" data-name="ask">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
				</div>
			</div>
			<div class="page-content">
				<div class="asking display-flex flex-direction-column align-items-center justify-content-center text-align-center">
					${avatarOf($h, people.value, other)}
					${!isDeclined.value && $h`<div class="preloader" key="waiting"></div>`}
					<div class="status text-align-center" id="status">${isDeclined.value ? `${theirName} ara no pot jugar` : `Esperant ${theirName}…`}</div>
					${!isDeclined.value && !isHere(other) && $h`<div class="block-footer no-margin" id="not-here">No té el joc obert. L’avisem perquè l’obri.</div>`}
					<a href="#" class="button button-tonal button-round button-large width-100 back" id="stop-asking">${isDeclined.value ? 'Torna' : 'Cancel·la'}</a>
				</div>
			</div>
		</div>`;
	};
}

// ---- Playing with one of them ----

function statusOf(state, waiting, other, people) {
	const theirName = nameOf(people, other);
	if (state.over) return `${state.winner === myId ? 'Has guanyat!' : `Ha guanyat ${theirName}`} ${pointsText(state)}`;
	return `${pointsText(state)}${waiting ? ` · Esperant ${theirName}` : ''}`;
}

async function Match(props, context) {
	const { $h, $el, $ref, $onMounted, $onBeforeUnmount } = context;
	const other = props.player;
	const people = await follow(context, 'people');
	const played = await follow(context, 'matches-with', { other });
	const topicId = played.value.topic;
	const stateNow = () => historyIn(played.value, other).now;
	// Until who asked has started it.
	const isStarting = $ref(!stateNow() || stateNow().over);

	const waiting = $ref(true);
	const countdown = $ref(0);
	const live = { ball: serve(true), paddles: { host: 0.5, guest: 0.5 }, moving: false, countdown: 0, isOtherPresent: false, heard: {}, sentAt: 0, frameAt: 0, scoring: false };
	const roleNow = ({ host }) => (host === myId ? 'host' : 'guest');

	const moved = ({ target, clientX, isPrimary }) => {
		const state = stateNow();
		if (!isPrimary || !state) return;
		const box = target.getBoundingClientRect();
		const x = Math.min(1 - PADDLE / 2, Math.max(PADDLE / 2, (clientX - box.left) / box.width));
		live.paddles[roleNow(state)] = roleNow(state) === 'guest' ? 1 - x : x;
	};

	const canvas = () => $el.value?.[0]?.querySelector('#board');
	const presenceSeen = $ref(0);
	const presenceChanged = () => presenceSeen.value++;
	$onMounted(() => presenceListeners.add(presenceChanged));
	$onBeforeUnmount(() => presenceListeners.delete(presenceChanged));

	let running = null;
	let stopHearing = () => {};
	$onMounted(() => {
		stopHearing = onEphemeral(topicId, message => hear(live, stateNow(), message));
		const frame = now => {
			running = requestAnimationFrame(frame);
			const state = stateNow();
			if (!canvas()) return;
			if (!state) return paint(canvas(), live, false);
			if (!state.over) advance(live, state, roleNow(state), topicId, now);
			liveOpponent = state.over ? null : other;
			if (isStarting.value && !state.over) isStarting.value = false;
			if (waiting.value === live.isOtherPresent) waiting.value = !live.isOtherPresent;
			if (countdown.value !== live.countdown) countdown.value = live.countdown;
			paint(canvas(), live, roleNow(state) === 'guest');
		};
		running = requestAnimationFrame(frame);
	});
	$onBeforeUnmount(() => {
		cancelAnimationFrame(running);
		liveOpponent = null;
		stopHearing();
	});

	const player = (person, won) => $h`
		<div class="player display-flex align-items-center" key=${person}>
			${avatarOf($h, people.value, person)}
			<div class="player-won">${won}</div>
		</div>`;

	return () => {
		const history = historyIn(played.value, other);
		const state = history.now;
		return $h`
		<div class="page" data-name="match">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title" id="match-title">${nameOf(people.value, other)}</div>
				</div>
			</div>
			<div class="page-content">
				<div class="game display-flex flex-direction-column align-items-center">
					<div class="players display-flex">
						${player(myId, history.mine)}
						${player(other, history.theirs)}
					</div>
					<div class="status text-align-center" id="status">${isStarting.value ? 'Començant…' : statusOf(state, waiting.value, other, people.value)}</div>
					<div class="board display-flex justify-content-center align-items-flex-start align-self-stretch no-swipeback"><canvas id="board" @pointerdown=${moved} @pointermove=${moved}></canvas>${countdown.value > 0 && state && !state.over && $h`<div class="countdown display-flex align-items-center justify-content-center" id="countdown">${countdown.value}</div>`}</div>
					${state?.over && !isStarting.value && $h`<a href=${`/ask/${other}/`} data-reload-current="true" class="button button-fill button-round button-large" id="again">Torna-hi</a>`}
				</div>
			</div>
		</div>`;
	};
}

// ---- A match, live ----

const SEND_EVERY_MS = 50;
const CALL_EVERY_MS = 1000;
// Without word from the other for this long, they are not looking.
const GONE_AFTER_MS = 700;
const COUNTDOWN_MS = 3000;
// Gone for less than this, the ball goes on without counting again.
const BLINK_MS = 2000;
const RETRY_AFTER_MS = 2000;
// Older than the last by less than this, a message was overtaken on its way;
// by more, their clock was changed.
const OVERTAKEN_MICROSECONDS = 5_000_000;

// Anyone who has the tool can send a message: only the player it speaks for
// is listened to.
function hear(live, state, { author, timestamp, type, payload }) {
	const from = type === 'ball' ? 'host' : 'guest';
	if (!state || author !== state[from]) return;
	const behind = (live.heard[from]?.timestamp ?? -Infinity) - timestamp;
	if (behind >= 0 && behind < OVERTAKEN_MICROSECONDS) return;
	live.heard[from] = { timestamp, at: performance.now() };
	if (from === 'guest') {
		live.paddles.guest = payload.x;
		return;
	}
	const { paddle, moving, countdown, ...ball } = payload;
	Object.assign(live, { ball, moving, countdown });
	live.paddles.host = paddle;
}

// The host's device decides where the ball is and who scores. The others
// move it on between one message and the next, so it does not jump.
function advance(live, state, role, topicId, now) {
	// After a pause, such as the phone locked, the ball goes on from there.
	const seconds = Math.min(0.05, Math.max(0, now - live.frameAt) / 1000);
	live.frameAt = now;
	const heard = who => performance.now() - (live.heard[who]?.at ?? -Infinity) < GONE_AFTER_MS;
	const present = heard(role === 'host' ? 'guest' : 'host');
	live.isOtherPresent = present;
	if (role === 'host') {
		if (present) {
			if (now - (live.lastPresentAt ?? -Infinity) > BLINK_MS) live.startsAt = now + COUNTDOWN_MS;
			live.lastPresentAt = now;
		}
		live.countdown = present ? Math.max(0, Math.ceil((live.startsAt - now) / 1000)) : 0;
		live.moving = present && live.countdown === 0 && !live.scoring;
	} else if (!present) Object.assign(live, { moving: false, countdown: 0 });

	if (live.moving) {
		const { ball, scored } = step(live.ball, live.paddles.host, live.paddles.guest, seconds);
		if (role === 'host') {
			live.ball = ball;
			if (scored) score(live, state, scored);
		} else if (!scored) live.ball = ball;
	}

	if (now - live.sentAt < (present ? SEND_EVERY_MS : CALL_EVERY_MS)) return;
	live.sentAt = now;
	const { ball, paddles, moving, countdown } = live;
	const [type, payload] = role === 'host' ? ['ball', { ...ball, paddle: paddles.host, moving, countdown }] : ['paddle', { x: paddles.guest }];
	// One lost is made up for by the next.
	sendEphemeral(topicId, type, payload).catch(console.warn);
}

// The ball waits until the point is kept.
async function score(live, state, to) {
	live.scoring = true;
	while (!(await write('add-point', { other: state.guest, after: state.last.hash, to }))) {
		await new Promise(resolve => setTimeout(resolve, RETRY_AFTER_MS));
	}
	live.scoring = false;
}

const app = startApp({
	routesMeanTheSameToAll: false,
	colors: { primary: '#0b7285' },
	routes: [
		{ path: '/', component: Players },
		{ path: '/ask/:player/', component: Ask },
		{ path: '/with/:player/', component: Match },
	],
});

// On opening, since only who has said who they are can be played with.
refreshMyProfile().then(offerToIntroduceMyself);
