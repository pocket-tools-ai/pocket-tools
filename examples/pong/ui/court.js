// The court is 1 by 1, the host's paddle along the bottom (y = 1) and the
// guest's along the top (y = 0). Speeds are in courts per second.
export const PADDLE = 0.24;
const HOST_LINE = 0.94;
const GUEST_LINE = 0.06;
const FIRST_SPEED = 0.55;
const FASTER = 1.06;
const TOP_SPEED = 1.6;

export function serve(towardsHost) {
	const angle = (Math.random() - 0.5) * 0.9;
	const way = towardsHost ? 1 : -1;
	return { x: 0.5, y: 0.5, vx: FIRST_SPEED * Math.sin(angle), vy: way * FIRST_SPEED * Math.cos(angle) };
}

// Off the walls but not the paddles.
function glide(ball, seconds) {
	let { x, vx } = ball;
	x += vx * seconds;
	if (x < 0 || x > 1) {
		x = x < 0 ? -x : 2 - x;
		vx = -vx;
	}
	return { ...ball, x, vx, y: ball.y + ball.vy * seconds };
}

function offPaddle(ball, line, paddle) {
	const speed = Math.min(TOP_SPEED, Math.hypot(ball.vx, ball.vy) * FASTER);
	// Off its edge the ball leaves at a slant, off its middle straight.
	const angle = ((ball.x - paddle) / (PADDLE / 2)) * 1.0;
	const away = line === HOST_LINE ? -1 : 1;
	return { ...ball, y: line, vx: speed * Math.sin(angle), vy: away * speed * Math.cos(angle) };
}

/** One step of the match: `{ ball, scored }`, `scored` being 'host', 'guest' or null. */
export function step(ball, hostPaddle, guestPaddle, seconds) {
	const next = glide(ball, seconds);
	const reaches = paddle => Math.abs(next.x - paddle) <= PADDLE / 2 + 0.02;
	if (ball.y < HOST_LINE && next.y >= HOST_LINE && reaches(hostPaddle)) {
		return { ball: offPaddle(next, HOST_LINE, hostPaddle), scored: null };
	}
	if (ball.y > GUEST_LINE && next.y <= GUEST_LINE && reaches(guestPaddle)) {
		return { ball: offPaddle(next, GUEST_LINE, guestPaddle), scored: null };
	}
	if (next.y > 1.05) return { ball: serve(false), scored: 'guest' };
	if (next.y < -0.05) return { ball: serve(true), scored: 'host' };
	return { ball: next, scored: null };
}

const canvasColors = canvas => {
	const style = getComputedStyle(canvas);
	return name => style.getPropertyValue(name).trim();
};

/**
 * Draws the court as large as its parent has room for. Each player sees
 * their own paddle at the bottom: `turned`, the guest's is the host's turned
 * round.
 */
export function paint(canvas, { ball, paddles }, turned) {
	const { clientWidth, clientHeight } = canvas.parentElement;
	const tall = Math.max(200, Math.min(clientHeight, clientWidth * 1.5, 620));
	const wide = tall / 1.5;
	const [pixelsWide, pixelsTall] = [wide, tall].map(length => Math.round(length * devicePixelRatio));
	if (canvas.width !== pixelsWide || canvas.height !== pixelsTall) {
		canvas.style.width = `${wide}px`;
		canvas.style.height = `${tall}px`;
		canvas.width = pixelsWide;
		canvas.height = pixelsTall;
	}
	const { width, height } = canvas;
	const pen = canvas.getContext('2d');
	const color = canvasColors(canvas);
	const at = (x, y) => (turned ? [(1 - x) * width, (1 - y) * height] : [x * width, y * height]);
	const thick = width / 30;

	pen.clearRect(0, 0, width, height);
	pen.strokeStyle = color('--line');
	pen.lineWidth = width / 120;
	pen.strokeRect(0, 0, width, height);
	pen.setLineDash([thick, thick]);
	pen.beginPath();
	pen.moveTo(0, height / 2);
	pen.lineTo(width, height / 2);
	pen.stroke();
	pen.setLineDash([]);

	for (const [x, line, name] of [[paddles.host, HOST_LINE, '--first'], [paddles.guest, GUEST_LINE, '--second']]) {
		const [centerX, centerY] = at(x, line);
		pen.fillStyle = color(name);
		pen.fillRect(centerX - (PADDLE * width) / 2, centerY - thick / 2, PADDLE * width, thick);
	}

	pen.fillStyle = color('--ink');
	pen.beginPath();
	pen.arc(...at(ball.x, ball.y), thick * 0.7, 0, Math.PI * 2);
	pen.fill();
}
