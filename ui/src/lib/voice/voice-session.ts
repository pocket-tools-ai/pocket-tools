export type VoiceState =
	'connecting' | 'listening' | 'speaking' | 'muted' | 'closed';

/**
 * A hands-free spoken conversation about the tool being edited. When the
 * person asks for a change, the session hands it over and says the answer.
 */
export interface VoiceSession {
	start(): Promise<void>;
	stop(): void;
	setMuted(muted: boolean): void;
	/** Resolves with what changed, which the voice then says. */
	onChangeRequest(handler: (request: string) => Promise<string>): void;
	onState(handler: (state: VoiceState) => void): void;
	/** What the voice is saying, as text, for whoever cannot listen. */
	onTranscript(handler: (text: string) => void): void;
}
