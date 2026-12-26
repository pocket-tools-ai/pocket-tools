// The live talk with the voice model: the tool editor opens in one, and the
// person goes between it and the text box. What is said in it is written
// in the conversation, and what the voice model asks for runs there.
import type { Talk } from '../VoiceOrb.svelte';
import { toast } from '../dialogs';
import { type Refused, gatewaySession, refusedOf } from '../gateway';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import {
	type Line,
	type Voice,
	startVoice,
	voiceInstructions,
	voiceOpening,
} from '../voice/voice';
import type { Conversation } from './conversation.svelte';
import type { Draft } from './draft';

/** A talk that lasted this long ran out of time, and is begun again. */
const MIN_TALK_BEFORE_RENEWAL_MS = 60_000;
/** A talk is paid for as long as it is open, also while nobody speaks: after
 * this long in silence it ends, back at home. */
const SILENCE_BEFORE_HANGING_UP_MS = 3 * 60_000;
const SILENCE_CHECK_INTERVAL_MS = 10_000;

export class LiveTalk {
	/** `off` at home, with the text box; `muted` by the person. */
	live = $state<'off' | 'connecting' | 'listening' | 'muted'>('connecting');
	speaking = $state(false);
	// The voice is no state of its own, only whether there is one.
	voice = $state.raw<Voice>();
	private talkedBefore = false;
	// The editor opens in its first talk, shown getting ready from the start
	// rather than at home for the moment before it begins.
	private firstTalkPending = true;
	private left = false;
	/** When either of them last spoke, or something was being done. */
	private lastActiveAt = 0;
	/** The turns still being said, as lines of the conversation that grow. */
	private turns: Partial<Record<Line['from'], string>> = {};
	/** A request it passed on was answered, and the answer is a line already:
	 * the turn it says it in next is not one more. */
	private answerShown = false;
	private sayingTheAnswer = false;
	private draft: Draft;
	private conversation: Conversation;

	/** Within a component, for as long as it is there. */
	constructor(draft: Draft, conversation: Conversation) {
		this.draft = draft;
		this.conversation = conversation;
		$effect(() => this.hear());
		$effect(() => {
			const checking = setInterval(
				() => this.hangUpAfterSilence(),
				SILENCE_CHECK_INTERVAL_MS,
			);
			return () => clearInterval(checking);
		});
	}

	private get silentForLong() {
		return Date.now() - this.lastActiveAt > SILENCE_BEFORE_HANGING_UP_MS;
	}

	private hangUpAfterSilence() {
		if (!this.voice) return;
		if (this.speaking || this.conversation.running) {
			this.lastActiveAt = Date.now();
		} else if (this.silentForLong) this.end();
	}

	// A change is not talked over: only Stop interrupts it.
	private get listening() {
		return this.live === 'listening' && this.conversation.running !== 'change';
	}

	private hear() {
		this.voice?.setListening(this.listening);
	}

	get talking(): Talk {
		if (this.conversation.running) return 'working';
		if (this.speaking) return 'speaking';
		const live = this.live;
		return live === 'listening' || live === 'muted' ? live : 'connecting';
	}

	/** The first talk, unless the person began to type or left meanwhile. */
	beginFirst() {
		if (!this.left && this.firstTalkPending) this.begin();
	}

	/** `asked` when the person asked for it, and is told if it can't be
	 * had; otherwise the editor stays at home quietly. */
	async begin(asked = false) {
		if (this.voice || (this.live !== 'off' && !this.firstTalkPending)) return;
		this.firstTalkPending = false;
		this.live = 'connecting';
		const startedAt = Date.now();
		const { draft, conversation } = this;
		try {
			const [session, { name, blank }] = await Promise.all([
				gatewaySession(),
				draft.now(),
			]);
			const started = await startVoice(session, {
				instructions: voiceInstructions(
					name,
					blank,
					conversation.lines.map(({ from, text }) => ({ from, text })),
				),
				// It greets once, not each time a talk begins.
				opening: this.talkedBefore ? '' : voiceOpening(blank),
				language: getLocale() === 'en' ? 'en-US' : 'ca-ES',
				calls: {
					requestChange: request =>
						this.answered(conversation.ask('change', request)),
					askQuestion: question =>
						this.answered(conversation.ask('question', question)),
					nameTool: async asked =>
						`The tool is now called "${await draft.rename(asked)}".`,
				},
				onSaid: (said, newTurn) => this.turnGrew('agent', said, newTurn),
				onHeard: (heard, newTurn) => this.turnGrew('person', heard, newTurn),
				onSpeaking: now => (this.speaking = now),
				onClosed: ended => {
					// The person ended it: it is not renewed.
					if (this.live === 'off') return;
					this.hungUp();
					if (this.left) return;
					this.live = 'off';
					const refused = refusedOf(ended);
					if (refused) void this.beginOnceGranted(refused);
					else if (
						Date.now() - startedAt > MIN_TALK_BEFORE_RENEWAL_MS &&
						!this.silentForLong
					)
						this.begin();
				},
			});
			// The person ended it, or left, while it was getting ready.
			if (this.left || this.live !== 'connecting') return started.close();
			this.voice = started;
			this.lastActiveAt = Date.now();
			this.talkedBefore = true;
			this.live = 'listening';
		} catch (error) {
			this.live = 'off';
			if (asked) console.warn('The tool editor has no voice', error);
			const refused = refusedOf(error);
			if (refused) void this.beginOnceGranted(refused);
			if (refused || !asked) return;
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
	private async beginOnceGranted(refused: Refused) {
		if (await this.conversation.refused(refused)) this.begin(true);
	}

	private answered<T>(asking: Promise<T>): Promise<T> {
		return asking.finally(() => (this.answerShown = true));
	}

	private turnGrew(from: Line['from'], text: string, newTurn: boolean) {
		this.lastActiveAt = Date.now();
		if (from === 'agent') {
			// What it says once an answer came in, in a turn of its own or in
			// the one it asked from, is that answer again.
			if (this.answerShown) this.sayingTheAnswer = true;
			else if (newTurn) this.sayingTheAnswer = false;
			this.answerShown = false;
			if (this.sayingTheAnswer) return;
		}
		const turn = this.turns[from];
		if (newTurn || turn === undefined)
			this.turns[from] = this.conversation.say(from, text);
		else this.conversation.resay(turn, text);
	}

	private hungUp() {
		this.voice = undefined;
		this.speaking = false;
		this.turns = {};
		this.answerShown = false;
		this.sayingTheAnswer = false;
	}

	/** Back home, to the text box: what was said stays in the conversation. */
	end() {
		// Typing before the first talk began: it does not begin.
		this.firstTalkPending = false;
		this.live = 'off';
		this.voice?.close();
		this.hungUp();
	}

	toggleMute() {
		const live = this.live;
		if (live !== 'listening' && live !== 'muted') return;
		this.live = live === 'listening' ? 'muted' : 'listening';
		this.lastActiveAt = Date.now();
		// Within the person's tap, which is when a webview lets sound wake.
		this.hear();
	}

	leave() {
		this.left = true;
		this.voice?.close();
	}
}
