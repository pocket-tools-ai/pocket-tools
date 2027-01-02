// The race on screen: full, a world of its own, with a way out.
import { LAPS } from './circuits.js';
import { keepLapIfBest, myBestLap, placeOnPath } from './laps.js';
import { nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, emptyScreen } from './lib/screens.js';
import { advanceRace, endRace, hasGone, raceNow, standingsOf } from './race.js';
import { openScene } from './scene.js';
import { differenceText, placeText, timeText } from './times.js';

// Alone nobody waits, so after a pause the race goes on from where it was.
const LONGEST_FRAME_ALONE_SECONDS = 0.25;
const LAP_SHOWN_FOR_MS = 2500;
const RESULTS_AFTER_MS = 2500;

export async function Race(props, context) {
	const { $h, $el, $f7router, $ref, $theme, $onMounted, $onBeforeUnmount } = context;
	const bestLaps = await follow(context, 'best-laps');
	const people = await follow(context, 'people');
	const race = raceNow();
	if (!race) {
		return () => $h`<div class="page no-navbar"><div class="page-content">${emptyScreen($h, { id: 'no-race', iosIcon: 'flag', mdIcon: 'flag', text: 'Aquesta cursa ja s’ha acabat.' })}</div></div>`;
	}
	const isAlone = race.others.length === 0;
	// The best lap when it began: a better one of this race is not chased in it.
	const ghostLap = isAlone && myBestLap(bestLaps.value, race.circuit);

	// What changes a few times in a race is in `$ref`s, and what does in every
	// frame is written in the page by hand.
	const problem = $ref(null);
	const countdown = $ref(null);
	const lapNumber = $ref(1);
	const place = $ref(race.slot + 1);
	const lapDone = $ref(null);
	const controls = $ref({ left: false, right: false, brake: false });

	const find = selector => $el.value?.[0]?.querySelector(selector);

	// ---- The fingers ----

	// Each finger drives what it touched first, until it is lifted.
	const fingers = new Map();
	const rememberFingers = () => {
		const touched = [...fingers.values()];
		controls.value = { left: touched.includes('left'), right: touched.includes('right'), brake: touched.includes('brake') };
	};
	const touch = event => {
		event.preventDefault();
		const box = event.currentTarget.getBoundingClientRect();
		const isBrake = event.target.closest('.race-brake') !== null;
		fingers.set(event.pointerId, isBrake ? 'brake' : event.clientX < box.left + box.width / 2 ? 'left' : 'right');
		rememberFingers();
	};
	const lift = ({ pointerId }) => {
		if (fingers.delete(pointerId)) rememberFingers();
	};

	// ---- What the race says ----

	const countdownNow = () => {
		if (race.clock >= 900) return null;
		return race.clock >= 0 ? 'Ja!' : String(Math.min(3, Math.ceil(-race.clock / 1000)));
	};
	const setIfChanged = (ref, value) => {
		if (ref.value !== value) ref.value = value;
	};

	let hideLap;
	const showLap = lap => {
		const difference = ghostLap ? lap.time - ghostLap.time : null;
		lapDone.value = { number: race.laps.length, time: lap.time, difference };
		clearTimeout(hideLap);
		hideLap = setTimeout(() => (lapDone.value = null), LAP_SHOWN_FOR_MS);
	};

	const keepLap = lap => {
		if (race.laps.every(({ time }) => time >= lap.time)) keepLapIfBest(bestLaps.value, race.circuit, lap);
	};

	let isGoingToResults = false;
	const goToResults = () => {
		if (isGoingToResults) return;
		isGoingToResults = true;
		$f7router.navigate('/results/', { reloadCurrent: true, transition: 'f7-fade' });
	};

	const showNames = () => {
		race.others.forEach((_, index) => {
			const label = find(`#name-${index}`);
			const over = scene.placeOfName(index);
			label.style.visibility = over ? 'visible' : 'hidden';
			if (over) label.style.transform = `translate(${over.x}px, ${over.y}px) translate(-50%, -100%)`;
		});
	};

	// ---- The loop ----

	let scene = null;
	let isDrawingLost = false;
	let isAskingToLeave = false;
	let running;
	let lastFrameAt = performance.now();
	let resultsTimer;

	const frame = () => {
		running = requestAnimationFrame(frame);
		const now = performance.now();
		const sinceLast = (now - lastFrameAt) / 1000;
		lastFrameAt = now;
		const seconds = isAlone ? Math.min(sinceLast, LONGEST_FRAME_ALONE_SECONDS) : sinceLast;
		const isPaused = isAlone && (isDrawingLost || isAskingToLeave);
		if (!isPaused) {
			const lapsBefore = race.laps.length;
			const { left, right, brake } = controls.value;
			advanceRace(race, { steering: right - left, isBraking: brake }, seconds);
			for (const lap of race.laps.slice(lapsBefore)) {
				showLap(lap);
				keepLap(lap);
			}
			if (race.finishedIn !== null) resultsTimer ??= setTimeout(goToResults, RESULTS_AFTER_MS);
		}
		setIfChanged(countdown, countdownNow());
		setIfChanged(lapNumber, Math.min(LAPS, race.laps.length + 1));
		setIfChanged(place, standingsOf(race).findIndex(({ slot }) => slot === race.slot) + 1);
		find('#clock').textContent = timeText(Math.max(0, race.finishedIn ?? race.clock));
		if (isDrawingLost) return;
		const isGhostOut = ghostLap && race.clock > 0 && race.finishedIn === null;
		const ghostPlace = isGhostOut ? placeOnPath(ghostLap.path, race.clock - race.lapStartedAt) : null;
		scene.draw(seconds, ghostPlace, other => !hasGone(race, other));
		showNames();
	};

	$onMounted(() => {
		scene = openScene(find('#scene'), race, {
			onLost: () => {
				isDrawingLost = true;
				// The brake goes from under the finger, which nothing would lift then.
				fingers.clear();
				rememberFingers();
				problem.value = 'El telèfon ha aturat el dibuix. Espera un moment…';
			},
			onRestored: () => {
				isDrawingLost = false;
				problem.value = null;
			},
		});
		if (!scene) {
			endRace(race);
			problem.value = 'Aquest telèfon no pot dibuixar en 3D, i sense això no s’hi pot córrer.';
			return;
		}
		lastFrameAt = performance.now();
		frame();
	});
	$onBeforeUnmount(() => {
		cancelAnimationFrame(running);
		clearTimeout(hideLap);
		clearTimeout(resultsTimer);
		scene?.close();
		if (!isGoingToResults) endRace(race);
	});

	// ---- Leaving ----

	const leave = () => {
		if (race.finishedIn !== null) return goToResults();
		if (!scene) return $f7router.back();
		isAskingToLeave = true;
		const dialog = confirmDestructive({
			title: 'Deixar la cursa?',
			text: isAlone ? 'Hauràs de tornar a començar.' : 'Els altres continuaran sense tu.',
			action: 'Deixa-la',
			onConfirm: () => $f7router.back(),
		});
		dialog.once('closed', () => (isAskingToLeave = false));
	};

	// Upright there is one, between the thumbs. Held sideways there are two, so
	// that whichever thumb is not turning reaches its own.
	const brake = id => $h`<div class=${`race-panel race-brake ${controls.value.brake ? 'race-pressed' : ''}`} id=${id} key=${id}>Frena</div>`;

	const lapNotice = ({ number, time, difference }) => $h`
		<div class="race-notice" id="lap-done" key="lap-done">
			<div>${number === LAPS ? 'Arribada!' : `Volta ${number}`}</div>
			<div class="race-large">${timeText(time)}</div>
			${difference !== null && $h`<div class=${difference < 0 ? 'race-faster' : ''}>${differenceText(difference)}</div>`}
		</div>`;

	return () => $h`
		<div class="page no-navbar no-swipeback" data-name="race">
			<div class="race" style=${{ backgroundColor: race.circuit.colors.skyLow }} @pointerdown=${touch} @pointerup=${lift} @pointercancel=${lift}>
				<canvas id="scene" aria-label="La cursa: toca a l’esquerra o a la dreta per girar"></canvas>
				${race.others.map(({ person }, index) => $h`<div class="race-name" id=${`name-${index}`} key=${person}>${nameOf(people.value, person)}</div>`)}
				<div class="race-panel race-top" style=${{ visibility: problem.value ? 'hidden' : 'visible' }}>
					<div>Volta ${lapNumber.value}/${LAPS}</div>
					<div class="race-large" id="clock"></div>
					${!isAlone && $h`<div id="place" key="place">${placeText(place.value)} de ${race.racers.length}</div>`}
				</div>
				${countdown.value && $h`<div class="race-notice race-countdown" id="countdown" key="countdown">${countdown.value}</div>`}
				${lapDone.value && lapNotice(lapDone.value)}
				${problem.value && $h`<div class="race-notice race-panel padding" id="problem" key="problem">${problem.value}</div>`}
				${!problem.value &&
				$h`<div class="race-controls display-flex justify-content-space-between align-items-center" key="controls">
					<div class=${`race-arrow ${controls.value.left ? 'race-pressed' : ''}`} id="arrow-left">${$theme.ios ? $h`<i class="icon f7-icons">arrowtriangle_left_fill</i>` : $h`<i class="icon material-icons">chevron_left</i>`}</div>
					${brake('brake')}
					${brake('second-brake')}
					<div class=${`race-arrow ${controls.value.right ? 'race-pressed' : ''}`} id="arrow-right">${$theme.ios ? $h`<i class="icon f7-icons">arrowtriangle_right_fill</i>` : $h`<i class="icon material-icons">chevron_right</i>`}</div>
				</div>`}
				<a href="#" class="link icon-only race-panel" id="leave-race" aria-label="Deixa la cursa" @pointerdown.stop=${() => {}} @click.prevent=${leave}>
					${$theme.ios ? $h`<i class="icon f7-icons">xmark</i>` : $h`<i class="icon material-icons">close</i>`}
				</a>
			</div>
		</div>`;
}
