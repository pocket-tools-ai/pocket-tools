import { readOnly } from './__api.js';
import { addStroke, askForName, askToRemove, eraseStrokes, titleOf, undoLast, withNotBackYet } from './boards.js';
import { followFingers } from './fingers.js';
import { avatarOf, nameOf, offerToIntroduceMyself } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, emptyScreen, escaped, leaveIfStillHere } from './lib/screens.js';
import { followOthersDrawing, tellAsItIsDrawn } from './live.js';
import { openMenu } from './menu.js';
import { paint } from './paint.js';
import { COLORS, WIDTHS, distanceBetween, simplified, touches } from './strokes.js';
import { pointOnBoard, viewMoved, viewOfAll } from './view.js';

// On the screen, in pixels.
const LEAST_BETWEEN_POINTS = 2;
const NOT_SEEN_IF_MISSING = 0.5;
const ERASER_REACH = 12;
// A longer stroke goes on as another, for the rules take no more points.
const MOST_POINTS = 1000;

// The same pen from one board to the next.
let pen = { color: 'ink', width: 70 };

export async function BoardPage(props, context) {
	const { $h, $f7, $el, $ref, $theme, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	const followed = await follow(context, 'board', { board: props.board });
	const people = await follow(context, 'people');
	// Worked out once for each change, and not for each frame.
	let board;
	const boardNow = () => (board ??= withNotBackYet(followed.value));
	const strokesNow = () => boardNow()?.strokes ?? [];

	const isErasing = $ref(false);
	const penShown = $ref(pen);
	const peopleDrawing = $ref([]);
	const redraws = $ref(0);
	let isGone = false;
	const redraw = () => {
		board = null;
		// What is being written may end when the person is already elsewhere.
		if (!isGone) redraws.value++;
	};

	// ---- The two canvases: what is drawn, and over it what is being drawn ----

	let view = null;
	let stroke = null;
	let teller = null;
	const erasing = new Set();

	const find = selector => $el.value?.[0]?.querySelector(selector);
	// What the bars leave of the page.
	const roomNow = () => {
		const { clientWidth, clientHeight } = find('#drawn');
		const { paddingTop, paddingBottom } = getComputedStyle(find('.page-content'));
		const [top, bottom] = [paddingTop, paddingBottom].map(parseFloat);
		return { left: 24, top: top + 24, width: clientWidth - 48, height: clientHeight - top - bottom - 48 };
	};

	const waitingToPaint = new Set();
	function paintSoon(...ids) {
		if (waitingToPaint.size === 0) requestAnimationFrame(paintWhatWaits);
		ids.forEach(id => waitingToPaint.add(id));
	}
	function paintWhatWaits() {
		const ids = [...waitingToPaint];
		waitingToPaint.clear();
		if (!boardNow() || !find('#drawn')) return;
		view ??= viewOfAll(board.strokes, roomNow());
		const strokes = {
			drawn: () => board.strokes.filter(({ hash }) => !erasing.has(hash)),
			// Its points still grow, and how to draw a list of them is remembered.
			'being-drawn': () => [...others.strokes(), ...(stroke ? [{ ...stroke, points: [...stroke.points] }] : [])],
		};
		for (const id of ids) paint(find(`#${id}`), strokes[id](), view);
	}
	const paintAll = () => paintSoon('drawn', 'being-drawn');

	const others = followOthersDrawing(props.board, () => {
		// The last message of a stroke may come after its operation.
		others.forgetLifted(followed.value.board?.strokes ?? []);
		const people = others.people();
		if (`${people}` !== `${peopleDrawing.value}`) peopleDrawing.value = people;
		paintSoon('being-drawn');
	});

	const showAll = () => {
		view = viewOfAll(strokesNow(), roomNow());
		paintAll();
	};

	// ---- Drawing and erasing ----

	const pointOf = place => [...pointOnBoard(view, place), ...(place.pressure === undefined ? [] : [place.pressure])];

	const startStroke = point => {
		stroke = { ...pen, points: [point] };
		teller = tellAsItIsDrawn(props.board, stroke);
		paintSoon('being-drawn');
	};

	const continueStroke = places => {
		for (const point of places.map(pointOf)) {
			if (distanceBetween(stroke.points.at(-1), point) * view.scale < LEAST_BETWEEN_POINTS) continue;
			stroke.points.push(point);
			if (stroke.points.length < MOST_POINTS) continue;
			finishStroke();
			startStroke(point);
		}
		paintSoon('being-drawn');
	};

	const finishStroke = () => {
		teller.tellTheRest();
		const points = simplified(stroke.points, NOT_SEEN_IF_MISSING / view.scale);
		addStroke(props.board, { ...stroke, points }, redraw);
		stroke = null;
	};

	const dropStroke = () => {
		teller.stop();
		stroke = null;
		paintSoon('being-drawn');
	};

	let erasedLast = null;
	const eraseTo = place => {
		const point = pointOnBoard(view, place);
		const reach = ERASER_REACH / view.scale;
		// A quick finger jumps from place to place, over what is between them.
		const steps = Math.max(1, Math.ceil(distanceBetween(erasedLast ?? point, point) / reach));
		const [fromX, fromY] = erasedLast ?? point;
		const passed = Array.from({ length: steps }, (_, step) => {
			const part = (step + 1) / steps;
			return [fromX + (point[0] - fromX) * part, fromY + (point[1] - fromY) * part];
		});
		erasedLast = point;
		for (const { hash, ...drawn } of strokesNow()) if (passed.some(at => touches(drawn, at, reach))) erasing.add(hash);
		paintSoon('drawn');
	};

	const stopErasing = () => {
		erasedLast = null;
		erasing.clear();
		paintSoon('drawn');
	};

	const finishErasing = async () => {
		// By their points: one still being written gets its hash only then.
		const touched = new Set(strokesNow().filter(({ hash }) => erasing.has(hash)).map(({ points }) => String(points)));
		if (touched.size > 0) await eraseStrokes(props.board, () => strokesNow().filter(({ points }) => touched.has(String(points))), redraw);
		stopErasing();
	};

	const fingersDo = {
		onDrawStart: place => (isErasing.value ? eraseTo(place) : startStroke(pointOf(place))),
		onDraw: places => (stroke ? continueStroke(places) : places.forEach(eraseTo)),
		onDrawEnd() {
			if (!stroke) return finishErasing();
			finishStroke();
			offerToIntroduceMyself();
		},
		// What others have seen begin is finished; what they have not was only
		// the first of two fingers.
		onSecondFinger() {
			if (!stroke) stopErasing();
			else if (teller.hasTold()) finishStroke();
			else dropStroke();
		},
		onGripMoved(before, after) {
			view = viewMoved(view, before, after);
			paintAll();
		},
	};

	// ---- The page around them ----

	const dark = matchMedia('(prefers-color-scheme: dark)');
	const resized = new ResizeObserver(paintAll);
	const withFingers = new WeakSet();
	// The canvases go if the board is removed.
	const followCanvas = () => {
		const canvas = find('#being-drawn');
		if (!canvas || withFingers.has(canvas)) return;
		withFingers.add(canvas);
		followFingers(canvas, { canDraw: !readOnly, ...fingersDo });
		resized.observe(canvas);
	};
	$onMounted(() => {
		followCanvas();
		dark.addEventListener('change', paintAll);
	});
	$onUpdated(() => {
		others.forgetLifted(followed.value.board?.strokes ?? []);
		followCanvas();
		paintAll();
	});
	$onBeforeUnmount(() => {
		isGone = true;
		teller?.stop();
		others.stop();
		resized.disconnect();
		dark.removeEventListener('change', paintAll);
	});

	// Without a backdrop, touching the board closes it and already draws.
	const showPenOptions = ({ target }) => $f7.popover.create({ el: '#pen-options', targetEl: target.closest('a'), backdrop: false }).open();

	const choosePen = change => {
		pen = { ...pen, ...change };
		penShown.value = pen;
		isErasing.value = false;
		$f7.popover.close('#pen-options');
	};

	const askToClear = () =>
		confirmDestructive({
			title: 'Buidar la pissarra?',
			text: 'S’esborrarà tot el que hi ha dibuixat, per a tothom.',
			action: 'Buida',
			onConfirm: () => eraseStrokes(props.board, strokesNow, redraw),
		});

	const showMenu = ({ target }) => {
		// Someone may remove it while the menu is open.
		const shown = board;
		openMenu(target.closest('a'), escaped(titleOf(shown)), [
			{ text: 'Canvia el nom', icons: ['pencil', 'edit'], onClick: () => askForName($f7, shown) },
			...(shown.strokes.length > 0 ? [{ text: 'Buida', icons: ['clear', 'layers_clear'], color: 'red', onClick: askToClear }] : []),
			...(shown.isMine ? [{ text: 'Esborra', icons: ['trash', 'delete'], color: 'red', onClick: () => askToRemove(shown, () => leaveIfStillHere(context)) }] : []),
		]);
	};

	const icon = (iosIcon, mdIcon) => ($theme.ios ? $h`<i class="icon f7-icons">${iosIcon}</i>` : $h`<i class="icon material-icons">${mdIcon}</i>`);
	// Neither platform's icons have a rubber.
	const eraserIcon = () => $h`
		<svg class="icon" viewBox="0 0 24 24" width=${$theme.ios ? 28 : 24} height=${$theme.ios ? 28 : 24} fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round">
			<path d="M8 19l-4-4a1.8 1.8 0 0 1 0-2.6L12.4 4a1.8 1.8 0 0 1 2.6 0l5 5a1.8 1.8 0 0 1 0 2.6L12.6 19zM8.2 8.2l7.6 7.6M12.6 19H20"></path>
		</svg>`;
	const dot = ({ color, width }) => $h`<span class="dot" style=${{ backgroundColor: `var(--${color})`, '--width': `${6 + width / 8}px` }}></span>`;

	const toolbar = () => $h`
		<div class="toolbar toolbar-bottom" id="tools">
			<div class="toolbar-inner">
				<div class="toolbar-pane">
					<a href="#" class="link icon-only" id="use-pen" aria-label="Llapis" aria-pressed=${`${!isErasing.value}`} @click.prevent=${() => (isErasing.value = false)}>${icon('pencil', 'edit')}</a>
					<a href="#" class="link icon-only" id="use-eraser" aria-label="Goma" aria-pressed=${`${isErasing.value}`} @click.prevent=${() => (isErasing.value = true)}>${eraserIcon()}</a>
					<a href="#" class="link icon-only" id="choose-pen" aria-label="Color i gruix" @click.prevent=${showPenOptions}>${dot(penShown.value)}</a>
					<a href="#" class=${`link icon-only ${board.myActions.length > 0 ? '' : 'disabled'}`} id="undo" aria-label="Desfés" @click.prevent=${() => undoLast(props.board)}>${icon('arrow_uturn_left', 'undo')}</a>
					<a href="#" class="link icon-only" id="show-all" aria-label="Mostra-ho tot" @click.prevent=${showAll}>${icon('viewfinder', 'fit_screen')}</a>
				</div>
			</div>
		</div>`;

	const penOptions = () => $h`
		<div class="popover" id="pen-options">
			<div class="popover-inner padding">
				<div class="grid grid-cols-4">
					${Object.entries(COLORS).map(
						([color, colorName]) => $h`
							<a href="#" class="link icon-only color-choice" key=${color} data-color=${color} aria-label=${colorName} aria-pressed=${`${penShown.value.color === color}`} @click.prevent=${() => choosePen({ color })}>${dot({ color, width: 160 })}</a>`,
					)}
				</div>
				<div class="segmented segmented-strong margin-top">
					${Object.entries(WIDTHS).map(
						([width, widthName]) => $h`
							<a href="#" class=${`button ${penShown.value.width === Number(width) ? 'button-active' : ''}`} key=${width} data-width=${width} @click.prevent=${() => choosePen({ width: Number(width) })}>${widthName}</a>`,
					)}
					<span class="segmented-highlight"></span>
				</div>
			</div>
		</div>`;

	const personDrawing = person => $h`
		<div class="chip" key=${person}>
			<div class="chip-media">${avatarOf($h, people.value, person)}</div>
			<div class="chip-label">${nameOf(people.value, person)}</div>
		</div>`;

	return () => {
		board = null;
		boardNow();
		const isBlank = board?.strokes.length === 0 && peopleDrawing.value.length === 0;
		return $h`
		<div class="page board-page" data-name="board">
			<div class="navbar">
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title" id="board-title" @click=${() => board && !readOnly && askForName($f7, board)}>${board && titleOf(board)}</div>
					${board && !readOnly && $h`<div class="right"><a href="#" class="link icon-only" id="board-menu" aria-label="Més" @click.prevent=${showMenu}>${icon('ellipsis', 'more_vert')}</a></div>`}
				</div>
			</div>
			${board && !readOnly && toolbar()}
			<div class="page-content">
				${!board && emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquesta pissarra ja no hi és: algú l’ha esborrada.' })}
				${board && isBlank && emptyScreen($h, { id: 'blank', iosIcon: 'scribble', mdIcon: 'gesture', text: readOnly ? 'Encara no hi ha res dibuixat.' : 'Dibuixa amb un dit. Amb dos, mous la pissarra i l’amplies.' })}
				${board && $h`<canvas id="drawn" key="drawn"></canvas>`}
				${board && $h`<canvas id="being-drawn" class="no-swipeback" key="being-drawn"></canvas>`}
				${board && $h`<div class="people-drawing margin-top-half display-flex justify-content-center" id="people-drawing" key="people">${peopleDrawing.value.map(personDrawing)}</div>`}
			</div>
			${board && !readOnly && penOptions()}
		</div>`;
	};
}
