import { manifest, readOnly } from './__api.js';
import { avatarOf, myId, nameOf, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, firstNavbarClass, navbarClass, startApp } from './lib/screens.js';
import { Match, resultText } from './match-page.js';
import { followMyFleets } from './my-fleets.js';
import { followMatchesWith, historyWith, isGoingOn, isMyTurn, isRequest, redrawWithMatches } from './my-matches.js';

const { name } = await manifest();
document.title = name;

// ---- The matches, those waiting for this person first ----

const lastPlayed = ({ now }) => now?.last.timestamp ?? 0;
const othersIn = ({ profiles }) => Object.keys(profiles).filter(person => person !== myId);

async function Matches(props, context) {
	const { $h, $theme, $onUpdated } = context;
	const people = await follow(context, 'people');
	redrawWithMatches(context);

	// Whoever only looks plays with nobody.
	const followEveryone = () => readOnly || Promise.all(othersIn(people.value).map(followMatchesWith));
	await followEveryone();
	$onUpdated(followEveryone);

	const row = ({ person, history }) => $h`
		<li key=${person}>
			<a href=${`/with/${person}/`} class="item-link item-content match">
				<div class="item-media">${avatarOf($h, people.value, person)}</div>
				<div class="item-inner">
					<div class="item-title">
						${nameOf(people.value, person)}
						${history.now.isOver && $h`<div class="item-footer">${resultText(history.now, nameOf(people.value, person))}</div>`}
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
				${group('requests', 'Volen jugar amb tu', matches.filter(({ history }) => isRequest(history.now)))}
				${group('my-turn', 'Et toca', matches.filter(({ history }) => isMyTurn(history.now) && !isRequest(history.now)))}
				${group('their-turn', 'Esperant', matches.filter(({ history }) => isGoingOn(history.now) && !isMyTurn(history.now)))}
				${group('over', 'Acabades', matches.filter(({ history }) => !isGoingOn(history.now)))}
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
						${isGoingOn(historyWith(person).now) && $h`<div class="item-footer">Ja teniu una partida</div>`}</div>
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

// Before any match: what is owed in them, and drawn, needs the ships.
await followMyFleets();

const app = startApp({
	routesMeanTheSameToAll: false,
	colors: { primary: '#1f6fb5' },
	routes: [
		{ path: '/', component: Matches },
		{ path: '/new/', popup: { component: ChoosePlayer } },
		{ path: '/with/:player/new/', component: Match },
		{ path: '/with/:player/', component: Match },
	],
});

// On opening, since only who has said who they are can be played with.
refreshMyProfile().then(offerToIntroduceMyself);
