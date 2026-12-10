// Sound as the voice models take and give it: one channel of 16-bit samples,
// little-endian, carried as base64 text.

/** Averages a signal down to a lower rate. One at or under it comes back
 * as it is. */
export function downsample(
	samples: Float32Array,
	fromRate: number,
	toRate: number,
): Float32Array {
	if (fromRate <= toRate) return samples;
	const ratio = fromRate / toRate;
	const out = new Float32Array(Math.floor(samples.length / ratio));
	for (let i = 0; i < out.length; i++) {
		const start = Math.floor(i * ratio);
		const end = Math.min(samples.length, Math.floor((i + 1) * ratio));
		let sum = 0;
		for (let j = start; j < end; j++) sum += samples[j];
		out[i] = sum / Math.max(1, end - start);
	}
	return out;
}

export function toPcm16(samples: Float32Array): Uint8Array {
	const bytes = new Uint8Array(samples.length * 2);
	const view = new DataView(bytes.buffer);
	samples.forEach((sample, i) => {
		const clamped = Math.max(-1, Math.min(1, sample));
		view.setInt16(i * 2, Math.round(clamped * 0x7fff), true);
	});
	return bytes;
}

export function fromPcm16(bytes: Uint8Array): Float32Array<ArrayBuffer> {
	const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
	const samples = new Float32Array(Math.floor(bytes.byteLength / 2));
	for (let i = 0; i < samples.length; i++) {
		samples[i] = view.getInt16(i * 2, true) / 0x8000;
	}
	return samples;
}

export function toBase64(bytes: Uint8Array): string {
	let binary = '';
	// In pieces: too many arguments at once overflow the stack.
	for (let i = 0; i < bytes.length; i += 0x8000) {
		binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
	}
	return btoa(binary);
}

export function fromBase64(text: string): Uint8Array {
	const binary = atob(text);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
	return bytes;
}
