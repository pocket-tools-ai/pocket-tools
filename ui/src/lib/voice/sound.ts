import { type Microphone, Speaker, openMicrophone } from './audio';
import { nativeSound } from './native-sound';

export interface LiveSound {
	/** Where it does not, the model must not hear its own voice, so the person
	 * can't talk over it. */
	cancelsEcho: boolean;
	openMicrophone(onChunk: (pcm16: Uint8Array) => void): Promise<Microphone>;
	speaker(onSpeaking: (speaking: boolean) => void): {
		play(samples: Float32Array<ArrayBuffer>, rate: number): void;
		hush(): void;
		wake(): void;
		close(): void;
		level(): number;
	};
}

const webviewSound = (cancelsEcho: boolean): LiveSound => ({
	cancelsEcho,
	openMicrophone,
	speaker: onSpeaking => new Speaker(onSpeaking),
});

/** WebKitGTK cancels no echo, and other computers' webviews are not known to. */
export function soundFor(userAgent: string): LiveSound {
	if (/Android|iPhone|iPad/.test(userAgent)) return webviewSound(true);
	if (/Linux/.test(userAgent)) return nativeSound;
	return webviewSound(false);
}
