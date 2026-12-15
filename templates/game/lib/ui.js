import { watcher } from './signalium.js';

/**
 * `el('div', 'item-title', 'Pomes', footer)`: strings among the children
 * become text, never markup, so what people type is safe to pass.
 */
export function el(tag, className, ...children) {
	const node = document.createElement(tag);
	if (className) node.className = className;
	node.append(...children.filter(child => child !== null && child !== undefined && child !== false));
	return node;
}

// A watcher nobody holds on to may be collected and stop redrawing.
const drawing = [];

/** Calls `draw` with what `compute` returns, now and whenever it changes. */
export function drawWhenChanged(compute, draw) {
	const onScreen = watcher(compute);
	onScreen.addListener(() => draw(onScreen.value));
	drawing.push(onScreen);
	draw(compute());
}
