// Framework7's sortable moves a row inside its own list. This carries a card from
// one column to another with the finger, after a long press.
const LONG_PRESS = 400;
const TREMBLE_OF_A_FINGER = 8;
const EDGE = 44;
const PAUSE_BEFORE_NEXT_COLUMN = 600;
const SCROLL_BY_FRAME = 7;

const distanceTo = (x, { left, right }) => Math.max(left - x, x - right, 0);

/**
 * `board` scrolls sideways through its `[data-column]`, each with its
 * `[data-card]` inside its `[data-cards]`. Changes nothing in them: `onCarried(card, { column, before })` says
 * where the card would go, `before` being another card, or `undefined` at the
 * end. Then comes `onDropped()`, or `onPutBack()` if it goes nowhere. The card
 * has to stay in the page meanwhile, even if hidden: a phone stops telling
 * about a finger when what it touched is gone.
 */
export function carryCards(board, { onCarried, onDropped, onPutBack }) {
	let press = null;
	let hasJustDropped = false;

	const placeUnder = ({ x, y }) => {
		const columns = [...board.querySelectorAll('[data-column]')];
		const distances = columns.map(column => distanceTo(x, column.getBoundingClientRect()));
		const column = columns[distances.indexOf(Math.min(...distances))];
		const isBelowFinger = card => {
			const { top, height } = card.getBoundingClientRect();
			return top + height / 2 > y;
		};
		const before = [...column.querySelectorAll('[data-card]')].find(card => card !== press.card && isBelowFinger(card));
		return { column, before };
	};

	const scrollAtEdges = ({ column }) => {
		const cards = column.querySelector('[data-cards]');
		const { top, bottom } = cards.getBoundingClientRect();
		if (press.y < top + EDGE) cards.scrollTop -= SCROLL_BY_FRAME;
		if (press.y > bottom - EDGE) cards.scrollTop += SCROLL_BY_FRAME;

		const { left, right } = board.getBoundingClientRect();
		const side = press.x < left + EDGE ? -1 : press.x > right - EDGE ? 1 : 0;
		const now = performance.now();
		if (side !== press.side) Object.assign(press, { side, turnsAt: now + PAUSE_BEFORE_NEXT_COLUMN });
		if (side === 0 || now < press.turnsAt) return;
		board.scrollBy({ left: side * column.offsetWidth, behavior: 'smooth' });
		press.turnsAt = now + PAUSE_BEFORE_NEXT_COLUMN;
	};

	const followFinger = () => {
		if (!press?.picture) return;
		const place = placeUnder(press);
		onCarried(press.card.dataset.card, { column: place.column.dataset.column, before: place.before?.dataset.card });
		scrollAtEdges(place);
		requestAnimationFrame(followFinger);
	};

	const pickUp = () => {
		const { left, top, width } = press.card.getBoundingClientRect();
		press.picture = press.card.cloneNode(true);
		press.picture.classList.add('card-raised', 'carried-card');
		Object.assign(press.picture.style, { left: `${left}px`, top: `${top}px`, width: `${width}px` });
		document.body.append(press.picture);
		followFinger();
	};

	const letGo = () => {
		clearTimeout(press?.timer);
		press?.picture?.remove();
		press = null;
	};

	const putBack = () => {
		const wasCarrying = press?.picture;
		letGo();
		if (wasCarrying) onPutBack();
	};

	const touch = event => {
		hasJustDropped = false;
		const card = event.target.closest('[data-card]');
		if (press || !card || event.button !== 0) return;
		const { pointerId, clientX: x, clientY: y } = event;
		press = { card, pointerId, x, y, startX: x, startY: y, timer: setTimeout(pickUp, LONG_PRESS) };
	};

	const move = ({ pointerId, clientX: x, clientY: y }) => {
		if (pointerId !== press?.pointerId) return;
		Object.assign(press, { x, y });
		const [right, down] = [x - press.startX, y - press.startY];
		if (press.picture) press.picture.style.translate = `${right}px ${down}px`;
		else if (Math.hypot(right, down) > TREMBLE_OF_A_FINGER) letGo();
	};

	const lift = ({ pointerId }) => {
		if (pointerId !== press?.pointerId) return;
		if (!press.picture) return letGo();
		hasJustDropped = true;
		letGo();
		onDropped();
	};

	const cancel = ({ pointerId }) => pointerId === press?.pointerId && putBack();
	const keepFromScrolling = event => press?.picture && event.preventDefault();
	const keepFromOpeningMenu = event => press && event.preventDefault();

	// Letting go of a card is not a tap that opens it.
	const keepFromOpeningCard = event => {
		if (!hasJustDropped) return;
		event.preventDefault();
		event.stopPropagation();
	};

	board.addEventListener('pointerdown', touch);
	board.addEventListener('click', keepFromOpeningCard, { capture: true });
	// Passive, as they are if nothing is said, it could not stop the page from scrolling.
	board.addEventListener('touchmove', keepFromScrolling, { passive: false });
	board.addEventListener('contextmenu', keepFromOpeningMenu);
	document.addEventListener('pointermove', move);
	document.addEventListener('pointerup', lift);
	document.addEventListener('pointercancel', cancel);

	return {
		putBack,
		stop: () => {
			letGo();
			document.removeEventListener('pointermove', move);
			document.removeEventListener('pointerup', lift);
			document.removeEventListener('pointercancel', cancel);
		},
	};
}
