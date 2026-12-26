// The phone's microphone and speaker, for a voice model.
import { expectMicrophoneRequest } from '../microphone';
import { downsample, toPcm16 } from './pcm';

/** The rate voice models listen at. */
export const MICROPHONE_RATE = 16000;
const CHUNK_SAMPLES = 1024;

// Runs on the audio thread: gathers what the microphone hears into chunks.
const CHUNKS_WORKLET = `
class MicrophoneChunks extends AudioWorkletProcessor {
	constructor() {
		super();
		this.chunk = new Float32Array(${CHUNK_SAMPLES});
		this.filled = 0;
	}
	process(inputs) {
		const heard = inputs[0] && inputs[0][0];
		if (!heard) return true;
		for (let i = 0; i < heard.length; i++) {
			this.chunk[this.filled++] = heard[i];
			if (this.filled === this.chunk.length) {
				this.port.postMessage(this.chunk.slice());
				this.filled = 0;
			}
		}
		return true;
	}
}
registerProcessor('microphone-chunks', MicrophoneChunks);
`;

export interface Microphone {
	stop(): void;
	/** How loud what it hears is now, from 0 to 1. */
	level(): number;
}

/** How loud the sound out of `node` is at each call, from 0 to 1: speech
 * reaches the top, a quiet room stays near the bottom. What is measured
 * goes on to `onwards`. */
function loudnessOf(node: AudioNode, onwards: AudioNode): () => number {
	const analyser = node.context.createAnalyser();
	analyser.fftSize = 512;
	node.connect(analyser).connect(onwards);
	const samples = new Float32Array(analyser.fftSize);
	return () => {
		analyser.getFloatTimeDomainData(samples);
		let sum = 0;
		for (const sample of samples) sum += sample * sample;
		return Math.min(1, Math.sqrt(sum / samples.length) * 6);
	};
}

/** Asks for the microphone and calls `onChunk` with what it hears, as
 * 16-bit samples at `MICROPHONE_RATE`, until stopped. Rejects if the person
 * or the system says no. */
export async function openMicrophone(
	onChunk: (pcm16: Uint8Array) => void,
): Promise<Microphone> {
	await expectMicrophoneRequest();
	const stream = await navigator.mediaDevices.getUserMedia({
		audio: {
			channelCount: 1,
			echoCancellation: true,
			noiseSuppression: true,
			autoGainControl: true,
		},
	});
	const stop = () => stream.getTracks().forEach(track => track.stop());
	try {
		let context: AudioContext;
		try {
			context = new AudioContext({ sampleRate: MICROPHONE_RATE });
		} catch {
			// Some systems only run at their own rate.
			context = new AudioContext();
		}
		const worklet = URL.createObjectURL(
			new Blob([CHUNKS_WORKLET], { type: 'application/javascript' }),
		);
		try {
			await context.audioWorklet.addModule(worklet);
		} finally {
			URL.revokeObjectURL(worklet);
		}
		const chunks = new AudioWorkletNode(context, 'microphone-chunks');
		chunks.port.onmessage = ({ data }: MessageEvent<Float32Array>) =>
			onChunk(toPcm16(downsample(data, context.sampleRate, MICROPHONE_RATE)));
		const heard = context.createMediaStreamSource(stream);
		heard.connect(chunks);
		// A node is only run if it leads to the output: through silence.
		const silence = context.createGain();
		silence.gain.value = 0;
		chunks.connect(silence).connect(context.destination);
		const loudness = loudnessOf(heard, silence);
		await context.resume();
		return {
			stop() {
				stop();
				context.close().catch(() => {});
			},
			level: loudness,
		};
	} catch (error) {
		stop();
		throw error;
	}
}

/** Plays what a voice model says, piece after piece without gaps. */
export class Speaker {
	private context = new AudioContext();
	// Every piece goes out through it, so how loud they are can be heard.
	private out = this.context.createGain();
	private loudness = loudnessOf(this.out, this.context.destination);
	private playing = new Set<AudioBufferSourceNode>();
	private nextStart = 0;
	private onSpeaking: (speaking: boolean) => void;

	constructor(onSpeaking: (speaking: boolean) => void) {
		this.onSpeaking = onSpeaking;
	}

	/** How loud what it plays is now, from 0 to 1. */
	level(): number {
		return this.playing.size > 0 ? this.loudness() : 0;
	}

	play(samples: Float32Array<ArrayBuffer>, rate: number) {
		if (samples.length === 0) return;
		const buffer = this.context.createBuffer(1, samples.length, rate);
		buffer.copyToChannel(samples, 0);
		const source = this.context.createBufferSource();
		source.buffer = buffer;
		source.connect(this.out);
		const start = Math.max(this.context.currentTime + 0.02, this.nextStart);
		source.start(start);
		this.nextStart = start + buffer.duration;
		if (this.playing.size === 0) this.onSpeaking(true);
		this.playing.add(source);
		source.onended = () => {
			this.playing.delete(source);
			if (this.playing.size === 0) this.onSpeaking(false);
		};
	}

	/** Stops talking at once: the person talked over it. */
	hush() {
		const wasPlaying = this.playing.size > 0;
		for (const source of this.playing) {
			source.onended = null;
			source.stop();
		}
		this.playing.clear();
		this.nextStart = 0;
		if (wasPlaying) this.onSpeaking(false);
	}

	/** A webview may hold sound back until the person touches the screen. */
	wake() {
		this.context.resume().catch(() => {});
	}

	close() {
		this.hush();
		this.context.close().catch(() => {});
	}
}
