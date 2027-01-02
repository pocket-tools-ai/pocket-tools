import { manifest, readOnly } from './__api.js';
import { paint } from './board.js';
import { avatarOf, introduceMyself, myId, nameOf, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, firstNavbarClass, navbarClass, startApp, write } from './lib/screens.js';

const { name } = await manifest();
document.title = name;

// ---- What two people have played ----

// Followed by the first page, which stays under every other.
const matchesWith = new Map();

/** What this person and another have played: `now` is the last match, going on or over. */
function historyIn({ matches }, other) {
	const wonBy = person => matches.filter(({ winner }) => winner === person).length;
	return { matches, now: matches.at(-1) ?? null, mine: wonBy(myId), theirs: wonBy(other) };
}

const historyWith = other => historyIn(matchesWith.get(other)?.value ?? { matches: [] }, other);

const isGoingOn = ({ now }) => now !== null && !now.over;
const isMyTurn = history => isGoingOn(history) && history.now.next === myId;
// Someone started it, and this person has not moved in it yet.
const isRequest = history => isMyTurn(history) && history.now.board.filter(mark => mark !== null).length === 1;

// ---- The matches, those waiting for this person first ----

const lastPlayed = ({ now }) => now?.last.timestamp ?? 0;
const othersIn = ({ profiles }) => Object.keys(profiles).filter(person => person !== myId);

const RESULTS = { won: 'Has guanyat', lost: 'Has perdut', drawn: 'Empat' };
const resultOf = ({ winner }) => (!winner ? 'drawn' : winner === myId ? 'won' : 'lost');

async function Matches(props, context) {
	const { $h, $theme, $onUpdated, $update } = context;
	const people = await follow(context, 'people');
	const followed = new Set();

	// Whoever only looks plays with nobody.
	const followNewPeople = async () => {
		const newPeople = readOnly ? [] : othersIn(people.value).filter(person => !followed.has(person));
		newPeople.forEach(person => followed.add(person));
		await Promise.all(
			newPeople.map(async person => {
				matchesWith.set(person, await follow(context, 'matches-with', { other: person }));
			}),
		);
		return newPeople.length > 0;
	};
	await followNewPeople();
	$onUpdated(async () => {
		if (await followNewPeople()) $update();
	});

	const row = ({ person, history }) => $h`
		<li key=${person}>
			<a href=${`/with/${person}/`} class="item-link item-content match">
				<div class="item-media">${avatarOf($h, people.value, person)}</div>
				<div class="item-inner">
					<div class="item-title">
						${nameOf(people.value, person)}
						${!isGoingOn(history) && $h`<div class="item-footer">${RESULTS[resultOf(history.now)]}</div>`}
					</div>
					<div class="item-after">${history.mine} – ${history.theirs}</div>
				</div>
			</a>
		</li>`;

	const group = (id, title, matches) =>
		matches.length > 0 &&
		$h`<div key=${id} id=${id}>
			<div class="block-title">${title}</div>
			<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul>${matches.map(row)}</ul></div>
		</div>`;

	return () => {
		const matches = othersIn(people.value)
			.map(person => ({ person, history: historyWith(person) }))
			.filter(({ history }) => history.now)
			.sort((one, other) => lastPlayed(other.history) - lastPlayed(one.history));
		return $h`
		<div class="page" data-name="matches">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/new/" class="link icon-only" id="new-match" aria-label="Partida nova"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/new/" id="new-match" aria-label="Partida nova"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${group('requests', 'Volen jugar amb tu', matches.filter(({ history }) => isRequest(history)))}
				${group('my-turn', 'Et toca', matches.filter(({ history }) => isMyTurn(history) && !isRequest(history)))}
				${group('their-turn', 'Esperant', matches.filter(({ history }) => isGoingOn(history) && !isMyTurn(history)))}
				${group('over', 'Acabades', matches.filter(({ history }) => !isGoingOn(history)))}
				${matches.length === 0 &&
				emptyScreen($h, { id: 'empty', iosIcon: 'gamecontroller', mdIcon: 'sports_esports', text: readOnly ? 'Aquí hi ha les partides de cadascú. Per jugar cal l’app.' : 'Encara no tens cap partida. Toca + per començar-ne una.' })}
			</div>
		</div>`;
	};
}

// ---- Choosing who to play with ----

async function ChoosePlayer(props, context) {
	const { $h, $f7router, $theme } = context;
	const people = await follow(context, 'people');

	const choose = person => {
		$f7router.back();
		// In place of this popup, so that going back is to the first page.
		app.once('popupClosed', () => app.views.main.router.navigate(`/with/${person}/new/`));
	};

	const row = person => $h`
		<li key=${person}>
			<a href="#" class="item-link item-content person" @click.prevent=${() => choose(person)}>
				<div class="item-media">${avatarOf($h, people.value, person)}</div>
				<div class="item-inner">
					<div class="item-title">${nameOf(people.value, person)}
						${isGoingOn(historyWith(person)) && $h`<div class="item-footer">Ja teniu una partida</div>`}</div>
				</div>
			</a>
		</li>`;

	return () => {
		const others = othersIn(people.value);
		return $h`
		<div class="popup" id="choose-player">
			<div class="view"><div class="page">
				<div class=${navbarClass}>
					<div class="navbar-bg"></div>
					<div class="navbar-inner">
						<div class="left">
							<a href="#" class="link popup-close" aria-label="Cancel·la">
								<span class="if-not-md">Cancel·la</span>
								<i class="icon material-icons md-only">close</i>
							</a>
						</div>
						<div class="title">Amb qui?</div>
					</div>
				</div>
				<div class="page-content">
					${others.length > 0
						? $h`<div class=${`list list-strong-ios inset-ios list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id="people">${others.map(row)}</ul></div>`
						: emptyScreen($h, { id: 'nobody', iosIcon: 'person_2', mdIcon: 'group', text: 'Encara no hi ha ningú més. Comparteix l’eina amb qui vulguis jugar, i sortirà aquí quan l’obri.' })}
				</div>
			</div></div>
		</div>`;
	};
}

// ---- Playing with one of them ----

function statusOf(state, other, people) {
	if (!state) return 'Comences tu: toca una casella';
	if (!state.over) return state.next === myId ? 'Et toca' : `Li toca a ${nameOf(people, other)}`;
	if (!state.winner) return 'Empat';
	return state.winner === myId ? 'Has guanyat!' : `Ha guanyat ${nameOf(people, other)}`;
}

async function Match(props, context) {
	const { $h, $el, $ref, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	const other = props.player;
	const played = await follow(context, 'matches-with', { other });
	const people = await follow(context, 'people');
	const latest = () => historyIn(played.value, other).now;
	// Another match is only on this device until its first move, which is what
	// tells the other.
	const isStartingAnother = $ref(context.$f7route.path.endsWith('/new/'));
	const stateNow = () => (isStartingAnother.value && latest()?.over ? null : latest());
	const writing = $ref(false);

	// A second tap before the first is written would write it twice.
	const once = async work => {
		if (writing.value) return;
		writing.value = true;
		await work();
		writing.value = false;
	};
	const playAgain = () => (isStartingAnother.value = true);

	const emptyBoard = { board: Array(9).fill(null), line: null, lastCell: null };
	const play = async cell => {
		if (!stateNow() && !(await introduceMyself())) return;
		if (await write('move', { other, cell, another: isStartingAnother.value })) isStartingAnother.value = false;
	};

	const tapped = ({ target, clientX, clientY }) => {
		const box = target.getBoundingClientRect();
		const third = (at, from, size) => Math.min(2, Math.max(0, Math.floor(((at - from) / size) * 3)));
		const cell = third(clientY, box.top, box.height) * 3 + third(clientX, box.left, box.width);
		once(() => play(cell));
	};

	// The newest mark grows in: a loop runs only while it does, and the board
	// is still the rest of the time.
	const GROW_MS = 250;
	let growing = null;
	let drawnLast = stateNow()?.lastCell ?? null;
	const canvas = () => $el.value?.[0]?.querySelector('#board');
	function draw() {
		const state = stateNow() ?? emptyBoard;
		if (!canvas()) return;
		cancelAnimationFrame(growing);
		if (state.lastCell === drawnLast) return paint(canvas(), state, 1);
		drawnLast = state.lastCell;
		let began = null;
		const frame = now => {
			// From the first frame's own time: the clock may already be past it.
			began ??= now;
			const grown = Math.min(1, (now - began) / GROW_MS);
			paint(canvas(), state, grown);
			if (grown < 1) growing = requestAnimationFrame(frame);
		};
		growing = requestAnimationFrame(frame);
	}
	const dark = matchMedia('(prefers-color-scheme: dark)');
	const redraw = () => requestAnimationFrame(draw);
	const resized = new ResizeObserver(redraw);
	$onMounted(() => {
		resized.observe(canvas().parentElement);
		dark.addEventListener('change', redraw);
	});
	$onUpdated(draw);
	$onBeforeUnmount(() => {
		cancelAnimationFrame(growing);
		resized.disconnect();
		dark.removeEventListener('change', redraw);
	});

	const player = (person, won, isNext) => $h`
		<div class=${`player display-flex align-items-center ${isNext ? 'player-next' : ''}`} key=${person}>
			${avatarOf($h, people.value, person)}
			<div class="player-won">${won}</div>
		</div>`;

	return () => {
		const history = historyIn(played.value, other);
		const state = stateNow();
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
						${player(myId, history.mine, state && !state.over && state.next === myId)}
						${player(other, history.theirs, state && !state.over && state.next !== myId)}
					</div>
					<div class="status text-align-center" id="status">${statusOf(state, other, people.value)}</div>
					<div class="board display-flex justify-content-center align-items-flex-start align-self-stretch"><canvas id="board" @click=${tapped}></canvas></div>
					${state?.over && $h`<a href="#" class=${`button button-fill button-round button-large ${writing.value ? 'disabled' : ''}`} id="again" @click.prevent=${playAgain}>Torna-hi</a>`}
				</div>
			</div>
		</div>`;
	};
}

const app = startApp({
	routesMeanTheSameToAll: false,
	colors: { primary: '#c2410c' },
	routes: [
		{ path: '/', component: Matches },
		{ path: '/new/', popup: { component: ChoosePlayer } },
		{ path: '/with/:player/new/', component: Match },
		{ path: '/with/:player/', component: Match },
	],
});

// On opening, since only who has said who they are can be played with.
refreshMyProfile().then(offerToIntroduceMyself);
