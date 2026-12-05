import { pcm16ToFloat } from './pcm';

export const SPEAKER_RATE = 24000;

/** Plays 24 kHz 16-bit PCM chunks one after another, without gaps. */
export class Speaker {
	private context = new AudioContext({ sampleRate: SPEAKER_RATE });
	private playing = new Set<AudioBufferSourceNode>();
	private nextStart = 0;

	play(pcm: Uint8Array) {
		const samples = pcm16ToFloat(pcm);
		if (samples.length === 0) return;
		const buffer = this.context.createBuffer(1, samples.length, SPEAKER_RATE);
		buffer.copyToChannel(samples, 0);
		const source = this.context.createBufferSource();
		source.buffer = buffer;
		source.connect(this.context.destination);
		this.nextStart = Math.max(this.nextStart, this.context.currentTime);
		source.start(this.nextStart);
		this.nextStart += buffer.duration;
		this.playing.add(source);
		source.onended = () => this.playing.delete(source);
	}

	/** Drops whatever is still queued, when the person talks over the reply. */
	silence() {
		this.playing.forEach(source => source.stop());
		this.playing.clear();
		this.nextStart = 0;
	}

	close() {
		this.silence();
		this.context.close();
	}
}
