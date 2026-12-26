// The device's microphone and speaker, whichever of its sounds they go
// through.
import { type Microphone, Speaker, openMicrophone } from './audio';
import { nativeSound } from './native-sound';

/** What a voice model talks and listens through, so a test can stand in
 * for it. */
export interface LiveSound {
	/** Whether what the microphone hears comes without the echo of what the
	 * speaker plays. Where it does not, the model must not hear its own
	 * voice, and the person can't talk over it. */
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

/** The sound to talk with on the device `userAgent` names. A phone's
 * webview cancels the echo of what it plays. WebKitGTK, on Linux, cancels
 * none, so there the app plays and hears through its own sound, which
 * does. Other computers' webviews are not known to. */
export function soundFor(userAgent: string): LiveSound {
	if (/Android|iPhone|iPad/.test(userAgent)) return webviewSound(true);
	if (/Linux/.test(userAgent)) return nativeSound;
	return webviewSound(false);
}
