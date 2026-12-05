import { m } from '../paraglide/messages.js';
import { GeminiLiveSession } from './gemini-live-session';
import type { VoiceState } from './voice-session';

const stateText: Record<VoiceState, () => string> = {
	connecting: m.voice_connecting,
	listening: m.voice_listening,
	speaking: m.voice_speaking,
	muted: m.voice_muted,
	closed: () => '',
};

/** The obrador's spoken conversation, as state a page can show. */
export class Conversation {
	state = $state<VoiceState>('connecting');
	muted = $state(false);
	/** What the voice is saying, or why there is no voice. */
	said = $state('');
	unavailable = $state(false);
	private session = new GeminiLiveSession(import.meta.env.GEMINI_API_KEY);

	/** `applyChange` resolves with what changed, which the voice then says. */
	constructor(applyChange: (request: string) => Promise<string>) {
		this.session.onChangeRequest(applyChange);
		this.session.onState(state => (this.state = state));
		this.session.onTranscript(text => (this.said = text));
	}

	get status(): string {
		return this.said || stateText[this.state]();
	}

	start() {
		this.session.start().catch(error => {
			this.state = 'closed';
			this.unavailable = true;
			this.said = m.voice_unavailable({
				reason: error instanceof Error ? error.message : String(error),
			});
		});
	}

	stop() {
		this.session.stop();
	}

	toggleMute() {
		this.muted = !this.muted;
		this.session.setMuted(this.muted);
	}
}
