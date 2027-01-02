// Waiting for company: whoever asked, and who has joined, until the first starts it.
import { circuitWithId } from './circuits.js';
import { avatarOf, introduceMyself, myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, navbarClass } from './lib/screens.js';
import { beginRace } from './race.js';
import { MOST_RACERS, enterRoom, followStart, leaveRoom, redrawWithRooms, roomHostedBy } from './waiting-rooms.js';

// Whoever opens a room that was left hears it is there within this time.
const LOOKS_FOR_HOST_MS = 5000;

export async function Room(props, context) {
	const { $h, $f7router, $on, $ref, $onMounted, $onBeforeUnmount } = context;
	const { host } = props;
	const circuit = circuitWithId(props.circuit);
	const isMine = host === myId;
	const people = await follow(context, 'people');
	const isLookingForHost = $ref(true);
	redrawWithRooms(context);

	let hasLeft = false;
	const goToRace = race => {
		if (hasLeft) return;
		hasLeft = true;
		beginRace(race);
		leaveRoom();
		$f7router.navigate('/race/', { reloadCurrent: true, transition: 'f7-fade' });
	};

	let stopFollowing = () => {};
	let looking;
	// The router drops a move asked for while this page is still coming in.
	$on('pageAfterIn', async () => {
		if (!circuit) return;
		if (!(await introduceMyself())) return hasLeft || $f7router.back();
		if (hasLeft) return;
		enterRoom(host, circuit);
		if (!isMine) stopFollowing = followStart(goToRace);
	});
	$onMounted(() => (looking = setTimeout(() => (isLookingForHost.value = false), LOOKS_FOR_HOST_MS)));
	$onBeforeUnmount(() => {
		hasLeft = true;
		clearTimeout(looking);
		stopFollowing();
		leaveRoom();
	});

	const racer = person => $h`
		<li key=${person}>
			<div class="item-content">
				<div class="item-media">${avatarOf($h, people.value, person)}</div>
				<div class="item-inner"><div class="item-title">${person === myId ? 'Tu' : nameOf(people.value, person)}</div></div>
			</div>
		</li>`;

	const statusOf = racers => {
		if (!isMine) return `Esperant que ${nameOf(people.value, host)} doni la sortida…`;
		if (racers.length === 1) return 'Ho preguntem a qui té l’eina oberta. Quan s’hi apunti algú, podreu començar.';
		return racers.length === MOST_RACERS ? 'Ja hi sou tots.' : 'Comença quan vulguis, o espera que s’hi apunti algú més.';
	};

	return () => {
		const room = roomHostedBy(host);
		const racers = room?.racers ?? (isLookingForHost.value ? [host] : []);
		return $h`
		<div class="page" data-name="room">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${circuit?.name}</div>
				</div>
			</div>
			<div class="page-content">
				${circuit && racers.length > 0
					? $h`<div key="waiting">
						<div class="block-title">Hi correran</div>
						<div class="list list-strong inset list-dividers-ios"><ul id="racers">${racers.map(racer)}</ul></div>
						<div class="block text-align-center">
							${(!isMine || racers.length === 1) && $h`<div class="preloader" key="preloader"></div>`}
							<div class="margin-top" id="room-status">${statusOf(racers)}</div>
							${isMine && $h`<a href="#" class=${`button button-fill button-large button-round margin-top ${racers.length > 1 ? '' : 'disabled'}`} id="start-race" key="start" @click.prevent=${() => goToRace({ circuit, racers })}>Comença</a>`}
						</div>
					</div>`
					: emptyScreen($h, { id: 'room-gone', iosIcon: 'flag', mdIcon: 'flag', text: 'Aquesta cursa ja ha començat o ja no es fa.' })}
			</div>
		</div>`;
	};
}
