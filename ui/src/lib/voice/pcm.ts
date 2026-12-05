/**
 * Turns the microphone's float samples into the 16-bit little-endian PCM the
 * voice model takes, and its 16-bit replies back into float samples.
 */
export function floatToPcm16(samples: Float32Array): Uint8Array {
	const pcm = new DataView(new ArrayBuffer(samples.length * 2));
	samples.forEach((sample, index) => {
		const clamped = Math.max(-1, Math.min(1, sample));
		pcm.setInt16(
			index * 2,
			clamped < 0 ? clamped * 0x8000 : clamped * 0x7fff,
			true,
		);
	});
	return new Uint8Array(pcm.buffer);
}

export function pcm16ToFloat(pcm: Uint8Array): Float32Array<ArrayBuffer> {
	const view = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength);
	const samples = new Float32Array(Math.floor(pcm.byteLength / 2));
	for (let index = 0; index < samples.length; index++) {
		samples[index] = view.getInt16(index * 2, true) / 0x8000;
	}
	return samples;
}

/** Averages neighbouring samples down to `toRate`; good enough for speech. */
export function downsample(
	samples: Float32Array,
	fromRate: number,
	toRate: number,
): Float32Array {
	if (fromRate === toRate) return samples;
	const ratio = fromRate / toRate;
	const result = new Float32Array(Math.floor(samples.length / ratio));
	for (let index = 0; index < result.length; index++) {
		const start = Math.floor(index * ratio);
		const end = Math.min(samples.length, Math.floor((index + 1) * ratio));
		let sum = 0;
		for (let source = start; source < end; source++) sum += samples[source];
		result[index] = sum / Math.max(1, end - start);
	}
	return result;
}

export function bytesToBase64(bytes: Uint8Array): string {
	let binary = '';
	const chunk = 0x8000;
	for (let start = 0; start < bytes.length; start += chunk) {
		binary += String.fromCharCode(...bytes.subarray(start, start + chunk));
	}
	return btoa(binary);
}

export function base64ToBytes(base64: string): Uint8Array {
	const binary = atob(base64);
	const bytes = new Uint8Array(binary.length);
	for (let index = 0; index < binary.length; index++) {
		bytes[index] = binary.charCodeAt(index);
	}
	return bytes;
}
