const canvasColors = canvas => {
	const style = getComputedStyle(canvas);
	return name => style.getPropertyValue(name).trim();
};

/** Draws the board as large as its parent has room for, its newest mark `grown` from 0 to 1. */
export function paint(canvas, { board, line, lastCell }, grown) {
	const { clientWidth, clientHeight } = canvas.parentElement;
	const side = Math.max(120, Math.min(clientWidth, clientHeight, 420));
	canvas.style.width = canvas.style.height = `${side}px`;
	// As many pixels as the screen has, so lines stay sharp. This clears it.
	canvas.width = canvas.height = Math.round(side * devicePixelRatio);
	const size = canvas.width;
	const pen = canvas.getContext('2d');
	const color = canvasColors(canvas);
	const cellSize = size / 3;
	const centerOf = cell => [(cell % 3) * cellSize + cellSize / 2, Math.floor(cell / 3) * cellSize + cellSize / 2];
	const stroke = (...points) => {
		pen.beginPath();
		points.forEach(([fromX, fromY, toX, toY]) => {
			pen.moveTo(fromX, fromY);
			pen.lineTo(toX, toY);
		});
		pen.stroke();
	};
	pen.lineCap = 'round';

	pen.strokeStyle = color('--line');
	pen.lineWidth = size / 60;
	for (const at of [cellSize, 2 * cellSize]) stroke([at, size * 0.04, at, size * 0.96], [size * 0.04, at, size * 0.96, at]);

	pen.lineWidth = size / 30;
	board.forEach((mark, cell) => {
		if (mark === null) return;
		const [x, y] = centerOf(cell);
		const reach = cellSize * 0.28 * (cell === lastCell ? grown : 1);
		pen.strokeStyle = color(mark === 0 ? '--first' : '--second');
		if (mark === 0) return stroke([x - reach, y - reach, x + reach, y + reach], [x + reach, y - reach, x - reach, y + reach]);
		pen.beginPath();
		pen.arc(x, y, reach, 0, Math.PI * 2);
		pen.stroke();
	});

	if (line && grown === 1) {
		pen.strokeStyle = color('--ink');
		pen.lineWidth = size / 40;
		stroke([...centerOf(line[0]), ...centerOf(line[2])]);
	}
}
