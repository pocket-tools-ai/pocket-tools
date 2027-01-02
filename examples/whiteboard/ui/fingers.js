// One finger draws. As soon as there are two they move the board, and so does
// the one that is left, until all are lifted.
export function followFingers(canvas, { canDraw, onDrawStart, onDraw, onDrawEnd, onSecondFinger, onGripMoved }) {
	const fingers = new Map();
	let drawing = null;

	const placeOf = ({ clientX, clientY, pointerType, pressure }) => {
		const { left, top } = canvas.getBoundingClientRect();
		// A finger says a pressure too, but not its own.
		return { x: clientX - left, y: clientY - top, ...(pointerType === 'pen' && { pressure: Math.round(pressure * 100) }) };
	};

	const gripNow = () => {
		const [one, other = one] = [...fingers.values()];
		return { x: (one.x + other.x) / 2, y: (one.y + other.y) / 2, spread: Math.max(1, Math.hypot(one.x - other.x, one.y - other.y)) };
	};

	const placed = event => {
		if (event.button !== 0) return;
		canvas.setPointerCapture(event.pointerId);
		fingers.set(event.pointerId, placeOf(event));
		if (drawing !== null) {
			drawing = null;
			onSecondFinger();
		} else if (canDraw && fingers.size === 1) {
			drawing = event.pointerId;
			onDrawStart(placeOf(event));
		}
	};

	const moved = event => {
		if (!fingers.has(event.pointerId)) return;
		const before = gripNow();
		fingers.set(event.pointerId, placeOf(event));
		if (event.pointerId === drawing) {
			// Where it has been since the last frame, for a smoother line.
			const passed = event.getCoalescedEvents?.() ?? [];
			return onDraw((passed.length > 0 ? passed : [event]).map(placeOf));
		}
		onGripMoved(before, gripNow());
	};

	const lifted = ({ pointerId }) => {
		fingers.delete(pointerId);
		if (pointerId !== drawing) return;
		drawing = null;
		onDrawEnd();
	};

	canvas.addEventListener('pointerdown', placed);
	canvas.addEventListener('pointermove', moved);
	canvas.addEventListener('pointerup', lifted);
	canvas.addEventListener('pointercancel', lifted);
}
