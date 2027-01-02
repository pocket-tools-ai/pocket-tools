/** `24,31`, or `1:04,31` from a minute on. */
export function timeText(ms) {
	const hundredths = Math.floor(ms / 10);
	const minutes = Math.floor(hundredths / 6000);
	const seconds = String(Math.floor(hundredths / 100) % 60);
	const rest = String(hundredths % 100).padStart(2, '0');
	return minutes > 0 ? `${minutes}:${seconds.padStart(2, '0')},${rest}` : `${seconds},${rest}`;
}

/** `−0,42` when it is faster, and `+0,42` when it is slower. */
export const differenceText = ms => `${ms < 0 ? '−' : '+'}${timeText(Math.abs(ms))}`;

/** `1r`, `2n`, `3r`, `4t`, and from there on `5è`. */
export const placeText = place => `${place}${['r', 'n', 'r', 't'][place - 1] ?? 'è'}`;
