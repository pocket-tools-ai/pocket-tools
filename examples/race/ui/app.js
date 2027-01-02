import { get, manifest, offerApp, query, readOnly } from './__api.js';
import { LAPS, circuitWithId, circuits, mapOf } from './circuits.js';
import { leaderboardOf, myBestLap } from './laps.js';
import { avatarOf, myId, nameOf, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { detailNavbarClass, emptyScreen, escaped, firstNavbarClass, startApp } from './lib/screens.js';
import { Race } from './race-page.js';
import { beginRace } from './race.js';
import { Results } from './results-page.js';
import { Room } from './room-page.js';
import { timeText } from './times.js';
import { followRooms, peopleHere, redrawWithRooms, roomHostedBy, roomsOfOthers } from './waiting-rooms.js';

const { name } = await manifest();
document.title = name;

function mapPicture($h, circuit) {
	const { viewBox, path } = mapOf(circuit);
	const { colors } = circuit;
	return $h`
		<div class="map" style=${{ backgroundColor: colors.ground }}>
			<svg viewBox=${viewBox} aria-hidden="true">
				<path d=${path} stroke=${colors.shoulder} stroke-width="24"></path>
				<path d=${path} stroke="#ffffff" stroke-width="14"></path>
				<path d=${path} stroke="#4a4d57" stroke-width="10"></path>
			</svg>
		</div>`;
}

// ---- The circuits, who waits to race and who is here ----

async function Home(props, context) {
	const { $h, $theme } = context;
	const bestLaps = await follow(context, 'best-laps');
	const people = await follow(context, 'people');
	redrawWithRooms(context);

	const card = circuit => {
		const mine = myBestLap(bestLaps.value, circuit);
		return $h`
			<a href=${`/circuit/${circuit.id}/`} class="card circuit-card" key=${circuit.id}>
				${mapPicture($h, circuit)}
				<div class="card-content card-content-padding display-flex justify-content-space-between align-items-center">
					<b>${circuit.name}</b>
					<span>${mine ? `La teva millor volta: ${timeText(mine.time)}` : 'Encara no hi has corregut'}</span>
				</div>
			</a>`;
	};

	const waiting = ({ host, circuit, racers }) => $h`
		<li key=${host}>
			<a href=${`/room/${host}/${circuit.id}/`} class="item-link item-content">
				<div class="item-media">${avatarOf($h, people.value, host)}</div>
				<div class="item-inner">
					<div class="item-title">${nameOf(people.value, host)}<div class="item-footer">${circuit.name} · ${racers.length === 1 ? 'espera algú' : `ja són ${racers.length}`}</div></div>
					<div class="item-after">Hi vaig</div>
				</div>
			</a>
		</li>`;

	const person = id => $h`
		<li key=${id}>
			<div class="item-content">
				<div class="item-media">${avatarOf($h, people.value, id)}</div>
				<div class="item-inner"><div class="item-title">${nameOf(people.value, id)}</div></div>
			</div>
		</li>`;

	const group = (id, title, rows) =>
		rows.length > 0 &&
		$h`<div key=${id}>
			<div class="block-title">${title}</div>
			<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id=${id}>${rows}</ul></div>
		</div>`;

	return () => $h`
		<div class="page" data-name="home">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			<div class="page-content">
				${group('waiting', 'Busquen companyia per córrer', roomsOfOthers().map(waiting))}
				<div id="circuits" key="circuits">${circuits.map(card)}</div>
				${group('here', 'Ara hi són', peopleHere().filter(id => id in people.value.profiles).map(person))}
			</div>
		</div>`;
}

// ---- One circuit: racing on it, and its best laps ----

async function Circuit(props, context) {
	const { $h, $f7router } = context;
	const bestLaps = await follow(context, 'best-laps');
	const people = await follow(context, 'people');
	const circuit = circuitWithId(props.circuit);

	const raceAlone = () => {
		beginRace({ circuit });
		$f7router.navigate('/race/', { transition: 'f7-fade' });
	};
	const raceWithOthers = () => {
		if (readOnly) return offerApp();
		$f7router.navigate(`/room/${myId}/${circuit.id}/`);
	};

	const row = ({ person, time }, index) => $h`
		<li key=${person}>
			<div class="item-content">
				<div class="item-media"><span class="rank">${index + 1}</span>${avatarOf($h, people.value, person)}</div>
				<div class="item-inner">
					<div class="item-title">${person === myId ? $h`<b>Tu</b>` : nameOf(people.value, person)}</div>
					<div class="item-after">${timeText(time)}</div>
				</div>
			</div>
		</li>`;

	return () => {
		const leaderboard = circuit ? leaderboardOf(bestLaps.value, circuit) : [];
		return $h`
		<div class="page" data-name="circuit">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${circuit?.name}</div>
				</div>
			</div>
			<div class="page-content">
				${circuit
					? $h`<div key="circuit">
						<div class="block-title block-title-large detail-title">${circuit.name}</div>
						<div class="card">${mapPicture($h, circuit)}</div>
						<div class="block text-align-center">
							<div>${LAPS} voltes de ${Math.round(circuit.length)} metres</div>
							<a href="#" class="button button-fill button-large button-round margin-top" id="race-alone" @click.prevent=${raceAlone}>Corre</a>
							<a href="#" class="button button-tonal button-large button-round margin-top" id="race-with-others" @click.prevent=${raceWithOthers}>Corre amb altres</a>
						</div>
						${leaderboard.length > 0
							? $h`<div key="leaderboard">
								<div class="block-title">Millors voltes</div>
								<div class="list list-strong inset list-dividers-ios"><ul id="leaderboard">${leaderboard.map(row)}</ul></div>
							</div>`
							: $h`<div class="block text-align-center" id="no-laps" key="no-laps">Encara no hi ha cap temps. Fes-hi la primera volta.</div>`}
					</div>`
					: emptyScreen($h, { id: 'no-circuit', iosIcon: 'flag', mdIcon: 'flag', text: 'Aquest circuit no hi és.' })}
			</div>
		</div>`;
	};
}

const app = startApp({
	// A room or a race is of who is in it now: later, or for another, it is none.
	routesMeanTheSameToAll: false,
	colors: { primary: '#d6336c' },
	routes: [
		{ path: '/', component: Home },
		{ path: '/circuit/:circuit/', component: Circuit },
		{ path: '/room/:host/:circuit/', component: Room },
		{ path: '/race/', component: Race },
		{ path: '/results/', component: Results },
	],
});

// ---- Being asked to race ----

// Followed for as long as the tool is open, on whichever page.
let peopleNow = await get(query('people'));
query('people').subscribe(people => (peopleNow = people));

const alreadyAsked = new Set();
let question = null;

const isWaitingAlone = () => roomHostedBy(myId)?.racers.length === 1;
const isBusy = () => !isWaitingAlone() && ['/room/', '/race/'].some(start => app.views.main.router.currentRoute.path?.startsWith(start));

function askToJoin({ host, circuit }) {
	alreadyAsked.add(host);
	const dialog = app.dialog.create({
		title: `${escaped(nameOf(peopleNow, host))} vol córrer`,
		text: `Al circuit «${circuit.name}». T’hi apuntes?`,
		buttons: [{ text: 'Ara no' }, { text: 'Hi vaig', strong: true, onClick: () => app.views.main.router.navigate(`/room/${host}/${circuit.id}/`, { reloadCurrent: isWaitingAlone() }) }],
	});
	dialog.once('closed', () => (question = null));
	question = { host, dialog };
	dialog.open();
}

// Once for each time someone looks for company, unless this person is already
// with someone or being asked something else.
followRooms(() => {
	for (const host of alreadyAsked) if (!roomHostedBy(host)) alreadyAsked.delete(host);
	if (question && (!roomHostedBy(question.host) || isBusy())) question.dialog.close();
	// Of two who each wait alone only one is asked, or they would swap rooms.
	const mayAsk = ({ host }) => !alreadyAsked.has(host) && !(isWaitingAlone() && host > myId);
	const room = roomsOfOthers().find(mayAsk);
	if (room && !app.dialog.get() && !isBusy()) askToJoin(room);
});

// On opening, since others have to know who they race with.
refreshMyProfile().then(offerToIntroduceMyself);
