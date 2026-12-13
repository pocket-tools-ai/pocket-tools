// The phone's microphone and speaker, for a voice model.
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
	/** Whether it keeps what the phone plays out of what it hears. */
	cancelsEcho: boolean;
}

/** Asks for the microphone and calls `onChunk` with what it hears, as
 * 16-bit samples at `MICROPHONE_RATE`, until stopped. Rejects if the person
 * or the system says no. */
export async function openMicrophone(
	onChunk: (pcm16: Uint8Array) => void,
): Promise<Microphone> {
	const stream = await navigator.mediaDevices.getUserMedia({
		audio: {
			channelCount: 1,
			echoCancellation: true,
			noiseSuppression: true,
			autoGainControl: true,
		},
	});
	const stop = () => stream.getTracks().forEach(track => track.stop());
	// Only a phone's own echo cancelling keeps up with a voice that talks
	// back: a computer's webview may say it cancels, and still hear its
	// speakers.
	const settings = stream.getAudioTracks()[0]?.getSettings();
	const cancelsEcho =
		settings?.echoCancellation === true &&
		/Android|iPhone|iPad/.test(navigator.userAgent);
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
		context.createMediaStreamSource(stream).connect(chunks);
		// A node is only run if it leads to the output: through silence.
		const silence = context.createGain();
		silence.gain.value = 0;
		chunks.connect(silence).connect(context.destination);
		await context.resume();
		return {
			stop() {
				stop();
				context.close().catch(() => {});
			},
			cancelsEcho,
		};
	} catch (error) {
		stop();
		throw error;
	}
}

/** Plays what a voice model says, piece after piece without gaps. */
export class Speaker {
	private context = new AudioContext();
	private playing = new Set<AudioBufferSourceNode>();
	private nextStart = 0;
	private onSpeaking: (speaking: boolean) => void;

	constructor(onSpeaking: (speaking: boolean) => void) {
		this.onSpeaking = onSpeaking;
	}

	play(samples: Float32Array<ArrayBuffer>, rate: number) {
		if (samples.length === 0) return;
		const buffer = this.context.createBuffer(1, samples.length, rate);
		buffer.copyToChannel(samples, 0);
		const source = this.context.createBufferSource();
		source.buffer = buffer;
		source.connect(this.context.destination);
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
