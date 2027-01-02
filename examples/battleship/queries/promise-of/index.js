// Changing how this is written would make cheaters of all who promised before.
export function query({ ships, salt }) {
	return sha256([salt, ...ships.map(({ cell, vertical }) => `${cell}${vertical ? 'v' : 'h'}`)].join(' '));
}

const primes = Array.from({ length: 312 }, (_, number) => number).filter(number => {
	for (let divisor = 2; divisor * divisor <= number; divisor++) if (number % divisor === 0) return false;
	return number > 1;
});
const firstBitsAfterPoint = number => ((number - Math.floor(number)) * 2 ** 32) | 0;
const ROUND_CONSTANTS = primes.map(prime => firstBitsAfterPoint(Math.cbrt(prime)));
const INITIAL_STATE = primes.slice(0, 8).map(prime => firstBitsAfterPoint(Math.sqrt(prime)));

const rotated = (word, bits) => (word >>> bits) | (word << (32 - bits));

function paddedWords(text) {
	// It has only letters and numbers.
	const bytes = [...text].map(letter => letter.charCodeAt(0));
	const padded = new DataView(new ArrayBuffer(Math.ceil((bytes.length + 9) / 64) * 64));
	bytes.forEach((byte, at) => padded.setUint8(at, byte));
	padded.setUint8(bytes.length, 0x80);
	padded.setUint32(padded.byteLength - 4, bytes.length * 8);
	return Array.from({ length: padded.byteLength / 4 }, (_, at) => padded.getInt32(at * 4));
}

/** The SHA-256 of a text, in hexadecimal. */
function sha256(text) {
	const words = paddedWords(text);
	let state = INITIAL_STATE;
	for (let block = 0; block < words.length; block += 16) {
		const schedule = words.slice(block, block + 16);
		for (let at = 16; at < 64; at++) {
			const [early, late] = [schedule[at - 15], schedule[at - 2]];
			const mixedEarly = rotated(early, 7) ^ rotated(early, 18) ^ (early >>> 3);
			const mixedLate = rotated(late, 17) ^ rotated(late, 19) ^ (late >>> 10);
			schedule.push((schedule[at - 16] + mixedEarly + schedule[at - 7] + mixedLate) | 0);
		}
		let [a, b, c, d, e, f, g, h] = state;
		for (let round = 0; round < 64; round++) {
			const mixedE = rotated(e, 6) ^ rotated(e, 11) ^ rotated(e, 25);
			const chosen = (e & f) ^ (~e & g);
			const added = (h + mixedE + chosen + ROUND_CONSTANTS[round] + schedule[round]) | 0;
			const mixedA = rotated(a, 2) ^ rotated(a, 13) ^ rotated(a, 22);
			const majority = (a & b) ^ (a & c) ^ (b & c);
			[a, b, c, d, e, f, g, h] = [(added + mixedA + majority) | 0, a, b, c, (d + added) | 0, e, f, g];
		}
		const after = [a, b, c, d, e, f, g, h];
		state = state.map((word, at) => (word + after[at]) | 0);
	}
	return state.map(word => (word >>> 0).toString(16).padStart(8, '0')).join('');
}
