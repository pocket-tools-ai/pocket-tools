import { linesOf } from './strokes.js';

/** Draws strokes, in the colours `style.css` has for them, on a canvas as sharp as the screen. */
export function paint(canvas, strokes, view) {
	const [width, height] = [canvas.clientWidth, canvas.clientHeight].map(length => Math.round(length * devicePixelRatio));
	if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
	const pen = canvas.getContext('2d');
	const style = getComputedStyle(canvas);
	pen.resetTransform();
	pen.clearRect(0, 0, width, height);
	pen.scale(devicePixelRatio, devicePixelRatio);
	pen.translate(view.x, view.y);
	pen.scale(view.scale, view.scale);
	pen.lineCap = pen.lineJoin = 'round';
	const thinnestSeen = 1 / view.scale;
	for (const stroke of strokes) {
		pen.strokeStyle = style.getPropertyValue(`--${stroke.color}`);
		for (const line of linesOf(stroke)) {
			pen.lineWidth = Math.max(thinnestSeen, line.width);
			pen.stroke(new Path2D(line.path));
		}
	}
}
