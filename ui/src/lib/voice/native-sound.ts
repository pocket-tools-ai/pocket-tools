// The app's own microphone and speaker, for Linux: there the webview cancels
// no echo, so the app plays the voice model and hears the microphone itself,
// and takes what it played out of what it heard.
import { Channel, invoke } from '@tauri-apps/api/core';

import type { Microphone } from './audio';
import type { LiveSound } from './gemini-live';

/** How loud 16-bit samples are, from 0 to 1, as the webview's microphone
 * measures it: speech reaches the top, a quiet room stays near the bottom. */
export function loudnessOfPcm16(pcm16: Uint8Array): number {
	const view = new DataView(pcm16.buffer, pcm16.byteOffset, pcm16.byteLength);
	const samples = Math.floor(pcm16.byteLength / 2);
	if (samples === 0) return 0;
	let sum = 0;
	for (let i = 0; i < samples; i++) {
		const sample = view.getInt16(i * 2, true) / 0x8000;
		sum += sample * sample;
	}
	return Math.min(1, Math.sqrt(sum / samples) * 6);
}

async function openMicrophone(
	onChunk: (pcm16: Uint8Array) => void,
): Promise<Microphone> {
	let loudness = 0;
	const heard = new Channel<ArrayBuffer>();
	heard.onmessage = chunk => {
		const pcm16 = new Uint8Array(chunk);
		loudness = loudnessOfPcm16(pcm16);
		onChunk(pcm16);
	};
	const id = await invoke<number>('open_microphone', { heard });
	let open = true;
	return {
		stop() {
			if (!open) return;
			open = false;
			heard.onmessage = () => {};
			invoke('close_microphone', { id }).catch(() => {});
		},
		level: () => (open ? loudness : 0),
	};
}

interface SpeakerNews {
	speaking: boolean;
	level: number;
}

function speaker(onSpeaking: (speaking: boolean) => void) {
	let speaking = false;
	let loudness = 0;
	let closed = false;
	const news = new Channel<SpeakerNews>();
	news.onmessage = now => {
		loudness = now.speaking ? now.level : 0;
		if (now.speaking !== speaking) {
			speaking = now.speaking;
			onSpeaking(speaking);
		}
	};
	const opened = invoke<number>('open_speaker', { news });
	opened.catch(error => console.warn('The speaker could not open', error));
	// Pieces go one after another, so none overtakes the one before; those
	// still waiting when it is hushed are not played.
	let queue: Promise<unknown> = opened;
	let hushes = 0;
	const stopSpeaking = () => {
		loudness = 0;
		if (speaking) {
			speaking = false;
			onSpeaking(false);
		}
	};
	return {
		play(samples: Float32Array<ArrayBuffer>, rate: number) {
			if (closed || samples.length === 0) return;
			const hushesBefore = hushes;
			queue = queue
				.then(() => {
					if (hushes !== hushesBefore || closed) return;
					return invoke('play_voice', new Uint8Array(samples.buffer), {
						headers: { 'voice-rate': String(rate) },
					});
				})
				.catch(() => {});
		},
		hush() {
			hushes++;
			stopSpeaking();
			queue = queue.then(() => invoke('hush_voice')).catch(() => {});
		},
		wake() {},
		close() {
			if (closed) return;
			closed = true;
			news.onmessage = () => {};
			stopSpeaking();
			opened.then(id => invoke('close_speaker', { id })).catch(() => {});
		},
		level: () => loudness,
	};
}

export const nativeSound: LiveSound = {
	cancelsEcho: true,
	openMicrophone,
	speaker,
};
