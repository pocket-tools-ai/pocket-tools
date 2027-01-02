// Several taps in a row on a stepper are shown at once, and written as one
// change when they stop.
import { offerApp, readOnly } from './__api.js';
import { latestItem } from './items.js';
import { write } from './lib/screens.js';
import { quantityAfter, rounded } from './quantities.js';

const PAUSE_THAT_ENDS_THEM = 700;

const tapsByItem = new Map();
const redraws = new Set();
const redrawAll = () => redraws.forEach(redraw => redraw());

// What was written counts here until it comes back through the query, and
// from then on in the item: never in neither, nor in both.
const isOnItsWay = (taps, item) => taps.written !== 0 && taps.timesChangedBefore === item.timesIChangedQuantity;

export function quantityShown(item) {
	const taps = tapsByItem.get(item.hash);
	if (!taps) return item.quantity;
	return quantityAfter(item.quantity, taps.unwritten + (isOnItsWay(taps, item) ? taps.written : 0));
}

export function changeQuantity(item, by) {
	if (readOnly) return offerApp();
	const taps = tapsByItem.get(item.hash) ?? { unwritten: 0, written: 0 };
	tapsByItem.set(item.hash, taps);
	// Taking half a kilo where less is left takes what is left.
	taps.unwritten = rounded(taps.unwritten + Math.max(by, -quantityShown(item)));
	writeAfterPause(item.hash);
	redrawAll();
}

function writeAfterPause(hash) {
	const taps = tapsByItem.get(hash);
	clearTimeout(taps.timer);
	taps.timer = setTimeout(() => writeTaps(hash), PAUSE_THAT_ENDS_THEM);
}

async function writeTaps(hash) {
	const taps = tapsByItem.get(hash);
	const item = latestItem(hash);
	if (!item) return tapsByItem.delete(hash);
	if (taps.unwritten === 0) return;
	if (isOnItsWay(taps, item)) return writeAfterPause(hash);
	Object.assign(taps, { written: taps.unwritten, unwritten: 0, timesChangedBefore: item.timesIChangedQuantity });
	if (await write('change-quantity', { item: hash, by: taps.written })) return;
	taps.written = 0;
	redrawAll();
}

// Whoever taps and leaves the app at once has still taken it.
document.addEventListener('visibilitychange', () => {
	if (document.hidden) [...tapsByItem.keys()].forEach(writeTaps);
});

/** For a component that shows quantities. */
export function redrawWithTaps({ $update, $onMounted, $onBeforeUnmount }) {
	$onMounted(() => redraws.add($update));
	$onBeforeUnmount(() => redraws.delete($update));
}
