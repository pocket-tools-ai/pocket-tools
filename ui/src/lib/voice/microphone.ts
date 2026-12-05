import { downsample, floatToPcm16 } from './pcm';

export const MICROPHONE_RATE = 16000;

// Runs on the audio thread and hands every block of samples to the page.
const FORWARDER = `
class Forwarder extends AudioWorkletProcessor {
	process(inputs) {
		const channel = inputs[0][0];
		if (channel) this.port.postMessage(channel.slice());
		return true;
	}
}
registerProcessor('forwarder', Forwarder);
`;

/** Streams 16 kHz 16-bit PCM from the microphone until stopped. */
export class Microphone {
	muted = false;
	private stream?: MediaStream;
	private context?: AudioContext;

	async start(onChunk: (pcm: Uint8Array) => void) {
		this.stream = await navigator.mediaDevices.getUserMedia({
			audio: {
				channelCount: 1,
				// Hands-free: the reply plays through the speaker while the mic
				// is open, so the browser has to cancel it out.
				echoCancellation: true,
				noiseSuppression: true,
				autoGainControl: true,
			},
		});
		this.context = new AudioContext();
		const module = URL.createObjectURL(
			new Blob([FORWARDER], { type: 'text/javascript' }),
		);
		await this.context.audioWorklet.addModule(module);
		URL.revokeObjectURL(module);

		const source = this.context.createMediaStreamSource(this.stream);
		const forwarder = new AudioWorkletNode(this.context, 'forwarder');
		const rate = this.context.sampleRate;
		forwarder.port.onmessage = (event: MessageEvent<Float32Array>) => {
			if (this.muted) return;
			onChunk(floatToPcm16(downsample(event.data, rate, MICROPHONE_RATE)));
		};
		source.connect(forwarder);
	}

	stop() {
		this.stream?.getTracks().forEach(track => track.stop());
		this.context?.close();
		this.stream = undefined;
		this.context = undefined;
	}
}
