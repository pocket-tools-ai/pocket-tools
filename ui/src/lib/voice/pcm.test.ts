import { describe, expect, it } from 'vitest';

import {
	base64ToBytes,
	bytesToBase64,
	downsample,
	floatToPcm16,
	pcm16ToFloat,
} from './pcm';

describe('pcm', () => {
	it('round-trips samples through 16-bit pcm', () => {
		const samples = new Float32Array([0, 0.5, -0.5, 1, -1]);
		const back = pcm16ToFloat(floatToPcm16(samples));
		back.forEach((sample, index) =>
			expect(sample).toBeCloseTo(samples[index], 3),
		);
	});

	it('clamps samples outside the audible range', () => {
		const back = pcm16ToFloat(floatToPcm16(new Float32Array([3, -3])));
		expect(back[0]).toBeCloseTo(1, 3);
		expect(back[1]).toBeCloseTo(-1, 3);
	});

	it('writes little-endian samples', () => {
		expect([...floatToPcm16(new Float32Array([0.5]))]).toEqual([0xff, 0x3f]);
	});

	it('downsamples 48 kHz to 16 kHz by averaging', () => {
		const samples = new Float32Array([0, 0.3, 0.6, 0.9, 0.9, 0.9]);
		const result = downsample(samples, 48000, 16000);
		expect(result.length).toBe(2);
		expect(result[0]).toBeCloseTo(0.3);
		expect(result[1]).toBeCloseTo(0.9);
	});

	it('round-trips bytes through base64', () => {
		const bytes = new Uint8Array(70000).map((_, index) => index % 256);
		expect(base64ToBytes(bytesToBase64(bytes))).toEqual(bytes);
	});
});
