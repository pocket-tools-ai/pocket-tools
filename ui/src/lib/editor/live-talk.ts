// The live talk with the voice model: the tool editor opens in one, and the
// person goes between it and the text box. What is said in it is written
// in the conversation, and what the voice model asks for runs there.
import { signal, watcher } from 'signalium';

import type { Talk } from '../VoiceOrb.svelte';
import { backend } from '../backend';
import { toast } from '../dialogs';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import {
	type Line,
	type Voice,
	startVoice,
	voiceInstructions,
	voiceOpening,
} from '../voice/voice';
import type { Conversation } from './conversation';
import type { Draft } from './draft';

/** A talk that lasted this long ran out of time, and is begun again. */
const RENEWED_AFTER_MS = 60_000;

export class LiveTalk {
	/** `off` at home, with the text box; `muted` by the person. */
	live = signal<'off' | 'connecting' | 'listening' | 'muted'>('connecting');
	speaking = signal(false);
	voice = signal<Voice | undefined>(undefined);
	private talkedBefore = false;
	// The editor opens in its first talk, shown getting ready from the start
	// rather than at home for the moment before it begins.
	private firstTalkPending = true;
	private left = false;
	/** The turns still being said, as lines of the conversation that grow. */
	private turns: Partial<Record<Line['from'], number>> = {};
	private stopFollowingRequests: () => void;
	private draft: Draft;
	private conversation: Conversation;

	constructor(draft: Draft, conversation: Conversation) {
		this.draft = draft;
		this.conversation = conversation;
		const heard = watcher(
			() => ({ voice: this.voice.value, listening: this.listening }),
			{ equals: false },
		);
		this.stopFollowingRequests = heard.addListener(() => this.hear());
	}

	// A change is not talked over: only Stop interrupts it.
	private get listening() {
		return (
			this.live.value === 'listening' &&
			this.conversation.running.value !== 'change'
		);
	}

	private hear() {
		this.voice.value?.setListening(this.listening);
	}

	get talking(): Talk {
		if (this.conversation.running.value) return 'working';
		if (this.speaking.value) return 'speaking';
		const live = this.live.value;
		return live === 'listening' || live === 'muted' ? live : 'connecting';
	}

	/** The first talk, unless the person began to type or left meanwhile. */
	beginFirst() {
		if (!this.left && this.firstTalkPending) this.begin();
	}

	/** `asked` when the person asked for it, and is told if it can't be
	 * had; otherwise the editor stays at home quietly. */
	async begin(asked = false) {
		if (
			this.voice.value ||
			(this.live.value !== 'off' && !this.firstTalkPending)
		)
			return;
		this.firstTalkPending = false;
		this.live.value = 'connecting';
		const startedAt = Date.now();
		const { draft, conversation } = this;
		try {
			const [session, { name, blank }] = await Promise.all([
				backend.gateway.voiceSession(),
				draft.now(),
			]);
			const started = await startVoice(session, {
				instructions: voiceInstructions(
					name,
					blank,
					conversation.lines.value.map(({ from, text }) => ({ from, text })),
				),
				// It greets once, not each time a talk begins.
				opening: this.talkedBefore ? '' : voiceOpening(blank),
				language: getLocale() === 'en' ? 'en-US' : 'ca-ES',
				calls: {
					requestChange: request => conversation.ask('change', request),
					askQuestion: question => conversation.ask('question', question),
					nameTool: async asked =>
						`The tool is now called "${await draft.rename(asked)}".`,
					stop: () => conversation.stop(),
				},
				onSaid: (said, newTurn) => this.turnGrew('agent', said, newTurn),
				onHeard: (heard, newTurn) => this.turnGrew('person', heard, newTurn),
				onSpeaking: now => (this.speaking.value = now),
				onClosed: why => {
					// The person ended it: it is not renewed.
					if (this.live.value === 'off') return;
					this.hungUp();
					if (this.left) return;
					this.live.value = 'off';
					if (!this.refused(why) && Date.now() - startedAt > RENEWED_AFTER_MS)
						this.begin();
				},
			});
			// The person ended it, or left, while it was getting ready.
			if (this.left || this.live.value !== 'connecting') return started.close();
			this.voice.value = started;
			this.talkedBefore = true;
			this.live.value = 'listening';
		} catch (error) {
			this.live.value = 'off';
			if (asked) console.warn('The tool editor has no voice', error);
			const why = error instanceof Error ? error.message : String(error);
			if (this.refused(why) || !asked) return;
			const noMicrophone =
				error instanceof DOMException || !navigator.mediaDevices?.getUserMedia;
			toast(
				noMicrophone ? m.editor_no_microphone() : m.editor_voice_unavailable(),
				3500,
			);
		}
	}

	/** As the conversation's, and the person talks again once what was
	 * missing is there. */
	private refused(why: string): boolean {
		const granted = this.conversation.refused(why);
		granted?.then(now => {
			if (now) this.begin(true);
		});
		return granted !== undefined;
	}

	private turnGrew(from: Line['from'], text: string, newTurn: boolean) {
		const turn = this.turns[from];
		if (newTurn || turn === undefined)
			this.turns[from] = this.conversation.say(from, text);
		else this.conversation.resay(turn, text);
	}

	private hungUp() {
		this.voice.value = undefined;
		this.speaking.value = false;
		this.turns = {};
	}

	/** Back home, to the text box: what was said stays in the conversation. */
	end() {
		// Typing before the first talk began: it does not begin.
		this.firstTalkPending = false;
		this.live.value = 'off';
		this.voice.value?.close();
		this.hungUp();
	}

	toggleMute() {
		const live = this.live.value;
		if (live !== 'listening' && live !== 'muted') return;
		this.live.value = live === 'listening' ? 'muted' : 'listening';
		// Within the person's tap, which is when a webview lets sound wake.
		this.hear();
	}

	leave() {
		this.left = true;
		this.voice.value?.close();
		this.stopFollowingRequests();
	}
}
